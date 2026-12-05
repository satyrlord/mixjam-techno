//! The playback flight recorder. It keeps the last half minute of what the
//! output callback wrote to the device, and of what the device mixer gave
//! the callback, in rings that are allocated when the stream opens. A
//! watcher thread looks at the newest half second four times a second for
//! the sound of a fault: sustained loud broadband noise, a non-finite
//! sample, or a stream error. A capture writes the rings as WAV files and
//! the state of the device and the song as JSON to `diagnostics/<local
//! time>/` in the data folder, when asked or once a few seconds after a
//! fault.
//!
//! The callback side only stores into preallocated atomics and adds to
//! counters: it does not allocate, lock, or wait.
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Seconds of output that a capture holds.
pub(crate) const CAPTURE_SECONDS: usize = 30;
/// Seconds of ring beyond the capture: a callback may overwrite them while
/// a capture copies the ring. A callback writes far less than this.
const MARGIN_SECONDS: usize = 1;
/// How often the watcher looks at the output, and how much it looks at.
const WATCH_PERIOD: Duration = Duration::from_millis(250);
const WINDOW_SECONDS: f64 = 0.5;
/// Consecutive noisy windows that make a fault: four windows of half a
/// second, a quarter second apart, cover 1.25 seconds of noise.
pub(crate) const NOISE_WINDOWS: u32 = 4;
/// A channel is noisy when its level is above this RMS level...
pub(crate) const NOISE_RMS_DBFS: f32 = -15.0;
/// ...and its spectrum between `FLAT_LOW_HZ` and `FLAT_HIGH_HZ` is this flat:
/// the geometric over the arithmetic mean of its averaged power spectrum.
/// White noise measures about 0.98 in a half-second window. Mastered songs
/// measured at most 0.29 and solo hat, cymbal, and noise lanes at most 0.60;
/// a band-pass noise sweep measures about 0.3, as its low bands are empty.
pub(crate) const NOISE_FLATNESS: f32 = 0.75;
const FLAT_LOW_HZ: f64 = 40.0;
const FLAT_HIGH_HZ: f64 = 16_000.0;
/// How long after a fault an automatic capture is saved, so that the ring
/// holds both the onset and the noise.
const AUTO_DELAY: Duration = Duration::from_secs(4);
/// At most one automatic capture in this time.
const AUTO_INTERVAL: Duration = Duration::from_secs(5 * 60);
/// The most events that the log keeps.
const MAX_EVENTS: usize = 256;

/// Two rings of the same length: the device's samples as the callback wrote
/// them, and the mixer's samples before the callback replaced a non-finite
/// one and converted them to the device's sample type.
pub(crate) struct Ring {
    device: Box<[AtomicU32]>,
    source: Box<[AtomicU32]>,
    /// Samples published so far. The writer adds a callback's samples once
    /// it has stored them.
    written: AtomicU64,
    /// Samples at the oldest end of the ring that a capture does not read.
    margin: usize,
}

fn atomics(len: usize) -> Box<[AtomicU32]> {
    std::iter::repeat_with(|| AtomicU32::new(0))
        .take(len)
        .collect()
}

fn copy_ring_slice(ring: &[AtomicU32], start: u64, end: u64, len: u64, out: &mut Vec<f32>) {
    out.clear();
    out.extend(
        (start..end)
            .map(|index| f32::from_bits(ring[(index % len) as usize].load(Ordering::Relaxed))),
    );
}

impl Ring {
    fn new(frames: usize, margin_frames: usize, channels: usize) -> Self {
        let len = (frames + margin_frames).max(1) * channels.max(1);
        Self {
            device: atomics(len),
            source: atomics(len),
            written: AtomicU64::new(0),
            margin: margin_frames * channels.max(1),
        }
    }

    fn len(&self) -> usize {
        self.device.len()
    }

    /// The newest published samples, oldest first: at most `max`, whole
    /// frames of `channels`. With `source`, the mixer's samples too.
    /// Returns the published sample position at the end of the copy.
    fn copy(
        &self,
        max: usize,
        channels: usize,
        device: &mut Vec<f32>,
        source: Option<&mut Vec<f32>>,
    ) -> u64 {
        self.copy_range(max, channels, Some(device), source)
    }

    fn copy_range(
        &self,
        max: usize,
        channels: usize,
        mut device: Option<&mut Vec<f32>>,
        mut source: Option<&mut Vec<f32>>,
    ) -> u64 {
        let channels = channels.max(1) as u64;
        let len = self.len() as u64;
        let end = self.written.load(Ordering::Acquire);
        let count = (max as u64).min(len - self.margin as u64).min(end);
        let count = count - count % channels;
        let start = end - count;
        if let Some(device) = device.as_deref_mut() {
            copy_ring_slice(&self.device, start, end, len, device);
        }
        if let Some(source) = source.as_deref_mut() {
            copy_ring_slice(&self.source, start, end, len, source);
        }
        // A callback that ran during the copy can have stored up to a
        // margin of samples past what it published, over the oldest ones.
        let after = self.written.load(Ordering::Acquire);
        let intact = (after + self.margin as u64).saturating_sub(len);
        if intact > start {
            let stale = ((intact - start).div_ceil(channels) * channels).min(count) as usize;
            if let Some(device) = device {
                device.drain(..stale);
            }
            if let Some(source) = source {
                source.drain(..stale);
            }
        }
        end
    }
}

/// The ring, the callback's counters, and the count of sources on the
/// device's mixer, shared by the callback, the watcher, and the output.
pub(crate) struct Flight {
    pub(crate) channels: u16,
    device_channels: u16,
    pub(crate) sample_rate: u32,
    ring: Ring,
    writer_taken: AtomicBool,
    non_finite: AtomicU64,
    callbacks: AtomicU64,
    max_fill_ns: AtomicU64,
    late_fills: AtomicU64,
    stream_errors: AtomicU64,
    /// Sources added to the device's mixer that it has not dropped yet.
    pub(crate) sources: Arc<AtomicUsize>,
    /// The watcher's latest reading of each channel.
    readings: Mutex<Vec<Reading>>,
    /// When the last callback ran, for a reader that follows the device.
    stamp: DeviceStamp,
    /// The buffer that the stream asked for, in frames; 0 is the system's
    /// default.
    requested_buffer_frames: AtomicU32,
}

/// The last callback's time and position. The callback is the one writer:
/// it makes `seq` odd while it stores, and a reader tries again when `seq`
/// was odd or changed.
#[derive(Default)]
struct DeviceStamp {
    seq: AtomicU64,
    frames: AtomicU64,
    nanos: AtomicU64,
    period_ns: AtomicU64,
    callback_frames: AtomicU32,
}

/// What a reader knows of the device's position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DeviceTime {
    /// The frames in the ring when the last callback ended.
    pub(crate) frames: u64,
    /// When that callback started.
    pub(crate) at: Instant,
    /// The time from the callback before it, or none after the first one.
    pub(crate) period: Option<Duration>,
    /// Frames from the end of the ring to the sound that leaves the device
    /// at `at`: the queue that the callback filled, and the system's period.
    pub(crate) latency_frames: u64,
}

impl DeviceTime {
    /// Frames from the last callback's end to the sound that the device
    /// plays `lead` after `now`: negative while that sound is in the queue.
    /// Between callbacks the device goes on at the sample rate; without a
    /// callback the count stops one and a half periods on, as for a stopped
    /// stream.
    pub(crate) fn heard_offset(&self, now: Instant, lead: Duration, sample_rate: u32) -> i64 {
        let period = self.period.unwrap_or(Duration::from_millis(10));
        let since = now
            .saturating_duration_since(self.at)
            .min(period.mul_f32(1.5))
            + lead;
        let ahead = (since.as_secs_f64() * f64::from(sample_rate)).round() as i64;
        ahead - self.latency_frames as i64
    }
}

/// The instant that stamps count from.
fn epoch() -> Instant {
    static EPOCH: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

impl Flight {
    pub(crate) fn new(channels: u16, sample_rate: u32) -> Arc<Self> {
        Self::with_seconds(channels, sample_rate, CAPTURE_SECONDS, MARGIN_SECONDS)
    }

    fn with_seconds(
        channels: u16,
        sample_rate: u32,
        seconds: usize,
        margin_seconds: usize,
    ) -> Arc<Self> {
        let _ = epoch();
        let recorded_channels = channels.min(2);
        let rate = sample_rate as usize;
        Arc::new(Self {
            channels: recorded_channels,
            device_channels: channels,
            sample_rate,
            ring: Ring::new(
                seconds * rate,
                margin_seconds * rate,
                usize::from(recorded_channels),
            ),
            writer_taken: AtomicBool::new(false),
            non_finite: AtomicU64::new(0),
            callbacks: AtomicU64::new(0),
            max_fill_ns: AtomicU64::new(0),
            late_fills: AtomicU64::new(0),
            stream_errors: AtomicU64::new(0),
            sources: Arc::new(AtomicUsize::new(0)),
            readings: Mutex::new(Vec::new()),
            stamp: DeviceStamp::default(),
            requested_buffer_frames: AtomicU32::new(0),
        })
    }

    /// The buffer that the stream asked for; `None` is the system default.
    pub(crate) fn set_requested_buffer(&self, frames: Option<u32>) {
        self.requested_buffer_frames
            .store(frames.unwrap_or(0), Ordering::Relaxed);
    }

    /// Stamp the callback that started at `started` and wrote `frames`,
    /// after it published its samples.
    pub(crate) fn stamp(&self, started: Instant, frames: usize) {
        let stamp = &self.stamp;
        let nanos = started
            .saturating_duration_since(epoch())
            .as_nanos()
            .clamp(1, u128::from(u64::MAX)) as u64;
        let before = stamp.nanos.load(Ordering::Relaxed);
        let seq = stamp.seq.load(Ordering::Relaxed);
        stamp.seq.store(seq.wrapping_add(1), Ordering::Relaxed);
        std::sync::atomic::fence(Ordering::Release);
        let channels = u64::from(self.channels.max(1));
        stamp.frames.store(
            self.ring.written.load(Ordering::Relaxed) / channels,
            Ordering::Relaxed,
        );
        stamp.nanos.store(nanos, Ordering::Relaxed);
        stamp.period_ns.store(
            if before == 0 {
                0
            } else {
                nanos.saturating_sub(before)
            },
            Ordering::Relaxed,
        );
        stamp
            .callback_frames
            .store(frames.min(u32::MAX as usize) as u32, Ordering::Relaxed);
        stamp.seq.store(seq.wrapping_add(2), Ordering::Release);
    }

    /// The last callback's time and position, or `None` before the first.
    pub(crate) fn device_time(&self) -> Option<DeviceTime> {
        let stamp = &self.stamp;
        for _ in 0..64 {
            let seq = stamp.seq.load(Ordering::Acquire);
            if seq & 1 == 1 {
                std::hint::spin_loop();
                continue;
            }
            let frames = stamp.frames.load(Ordering::Relaxed);
            let nanos = stamp.nanos.load(Ordering::Relaxed);
            let period_ns = stamp.period_ns.load(Ordering::Relaxed);
            let callback_frames = stamp.callback_frames.load(Ordering::Relaxed);
            std::sync::atomic::fence(Ordering::Acquire);
            if stamp.seq.load(Ordering::Relaxed) != seq {
                continue;
            }
            if nanos == 0 {
                return None;
            }
            return Some(DeviceTime {
                frames,
                at: epoch() + Duration::from_nanos(nanos),
                period: (period_ns != 0).then(|| Duration::from_nanos(period_ns)),
                latency_frames: self.latency_frames(callback_frames),
            });
        }
        None
    }

    /// The estimated output delay for a callback of `callback_frames`. In a
    /// shared stream the callback fills the queue that the stream asked for
    /// (the system default is about two periods), and the system's mixer
    /// adds one more period.
    fn latency_frames(&self, callback_frames: u32) -> u64 {
        let period = u64::from(callback_frames);
        let requested = u64::from(self.requested_buffer_frames.load(Ordering::Relaxed));
        let queue = if requested == 0 {
            period * 2
        } else {
            requested.max(period)
        };
        queue + period
    }

    /// The callback's side of the ring. There is one writer.
    pub(crate) fn writer(self: &Arc<Self>) -> Writer {
        assert!(
            !self.writer_taken.swap(true, Ordering::Relaxed),
            "The flight recorder has one writer."
        );
        Writer {
            flight: Arc::clone(self),
            slot: (self.ring.written.load(Ordering::Relaxed) % self.ring.len() as u64) as usize,
            count: 0,
            channel: 0,
            device_channels: self.device_channels.max(1),
            recorded_channels: self.channels,
        }
    }

    /// Count one callback that took `elapsed` to write `frames`. A fill
    /// longer than frames/rate exceeds this modeled budget; it does not
    /// establish the callback cadence or a physical underrun.
    #[inline]
    pub(crate) fn record_fill(&self, frames: usize, elapsed: Duration) {
        let nanos = elapsed.as_nanos().min(u128::from(u64::MAX)) as u64;
        self.callbacks.fetch_add(1, Ordering::Relaxed);
        self.max_fill_ns.fetch_max(nanos, Ordering::Relaxed);
        let budget = frames as u64 * 1_000_000_000 / u64::from(self.sample_rate.max(1));
        if nanos > budget {
            self.late_fills.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub(crate) fn record_stream_error(&self) {
        self.stream_errors.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn stream_errors(&self) -> u64 {
        self.stream_errors.load(Ordering::Relaxed)
    }

    pub(crate) fn mixer_sources(&self) -> usize {
        self.sources.load(Ordering::Relaxed)
    }

    /// Copy up to `max_frames` newest interleaved frames from the mixer
    /// source ring, oldest first. Returns the published sample position at
    /// the end of the copy.
    pub(crate) fn copy_source(&self, max_frames: usize, out: &mut Vec<f32>) -> u64 {
        let channels = usize::from(self.channels.max(1));
        self.ring.copy_range(
            max_frames.saturating_mul(channels),
            channels,
            None,
            Some(out),
        )
    }

    fn counters(&self) -> Value {
        json!({
            "callbacks": self.callbacks.load(Ordering::Relaxed),
            "max_callback_fill_micros": self.max_fill_ns.load(Ordering::Relaxed) / 1000,
            "late_callbacks": self.late_fills.load(Ordering::Relaxed),
            "non_finite_samples_replaced": self.non_finite.load(Ordering::Relaxed),
            "stream_errors": self.stream_errors.load(Ordering::Relaxed),
            "mixer_sources": self.mixer_sources(),
        })
    }
}

/// What the output callback records of each sample it writes.
pub(crate) trait Tap {
    /// `source` is the mixer's sample, or `None` when it had none;
    /// `device` is the written sample read back as a float.
    fn sample(&mut self, source: Option<f32>, device: f32);
    /// The callback has written its buffer; `non_finite` samples of it
    /// were written as silence.
    fn finish(&mut self, non_finite: u64);
}

impl Tap for () {
    #[inline]
    fn sample(&mut self, _: Option<f32>, _: f32) {}
    #[inline]
    fn finish(&mut self, _: u64) {}
}

/// The callback's side of the ring.
pub(crate) struct Writer {
    flight: Arc<Flight>,
    slot: usize,
    count: u64,
    channel: u16,
    device_channels: u16,
    recorded_channels: u16,
}

impl Writer {
    /// Counts one device callback of `frames` frames that took `elapsed`.
    pub(crate) fn record_fill(&self, frames: usize, elapsed: Duration) {
        self.flight.record_fill(frames, elapsed);
    }

    /// Stamps the device callback that started at `started`.
    pub(crate) fn stamp(&self, started: Instant, frames: usize) {
        self.flight.stamp(started, frames);
    }
}

impl Tap for Writer {
    #[inline]
    fn sample(&mut self, source: Option<f32>, device: f32) {
        let ch = self.channel;
        self.channel = if ch + 1 >= self.device_channels {
            0
        } else {
            ch + 1
        };
        if ch >= self.recorded_channels {
            return;
        }
        let ring = &self.flight.ring;
        ring.source[self.slot].store(source.unwrap_or(0.0).to_bits(), Ordering::Relaxed);
        ring.device[self.slot].store(device.to_bits(), Ordering::Relaxed);
        self.slot += 1;
        if self.slot == ring.device.len() {
            self.slot = 0;
        }
        self.count += 1;
    }

    #[inline]
    fn finish(&mut self, non_finite: u64) {
        self.flight
            .ring
            .written
            .fetch_add(self.count, Ordering::Release);
        self.count = 0;
        self.channel = 0;
        if non_finite > 0 {
            self.flight
                .non_finite
                .fetch_add(non_finite, Ordering::Relaxed);
        }
    }
}

mod watcher;
pub(crate) use watcher::*;

#[cfg(test)]
pub(in crate::audio) mod tests;
