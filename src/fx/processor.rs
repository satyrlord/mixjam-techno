//! The return stage: runs the four FX buses on the send feeds and adds their
//! returns to the dry mix for live preview (`RenderQuality::Live`) and offline
//! export/stems (`RenderQuality::Offline`).
//!
//! Offline renders keep exact integer dry-path latency compensation (`latency_samples()`)
//! across all active buses and pass all returns through 4x true-peak safety limiting,
//! followed by the post-limiter ducker aligned to the return output time.
use super::parts::{Ducker, Line, SafetyLimiter, ceiling_with_gain};
use super::{BUSES, FxBus, FxBuses, Module, RenderQuality, delay, distortion, reverb};
use crate::master::dsp::{Smoothed, gain_to_db};
use crate::master::{FxBusMeterReading, MasterControl};
use std::sync::Arc;

/// The safety limiters' lookahead in Live mode: 5 ms.
pub(crate) const LOOKAHEAD: usize = RATE / 200;
/// Maximum offline latency across any active FX bus (Drive 72 + TruePeak limiter 252).
pub(crate) const MAX_OFFLINE_LATENCY: usize =
    distortion::Core::OFFLINE_LATENCY + SafetyLimiter::OFFLINE_LATENCY;
/// The longest tail that playback and export let ring after the song: one minute.
pub(crate) const TAIL_LIMIT: u64 = 60 * RATE as u64;
/// A cut (Clear Tail or a change of effect) fades the return out over 12 ms.
const CUT: usize = RATE * 12 / 1000;
/// A bus sleeps after two seconds without input or internal activity.
const SLEEP_AFTER: usize = 2 * RATE;
const RATE: usize = crate::audio::Mix::SAMPLE_RATE as usize;
const SILENCE: f64 = 1e-6;
/// The frames that a block run goes through bus by bus.
const CHUNK: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Empty,
    Delay,
    Reverb,
    Drive,
}

fn kind(module: &Module) -> Kind {
    match module {
        Module::Empty => Kind::Empty,
        Module::EchoformDelay(_) => Kind::Delay,
        Module::AetherformReverb(_) => Kind::Reverb,
        Module::EmberformDrive(_) => Kind::Drive,
    }
}

impl Kind {
    /// Effect core latency before SafetyLimiter (`Offline` FIR oversampling).
    fn effect_latency(self, quality: RenderQuality) -> usize {
        match (self, quality) {
            (Self::Drive, RenderQuality::Offline) => distortion::Core::OFFLINE_LATENCY,
            (Self::Delay, RenderQuality::Offline) => delay::Core::OFFLINE_LATENCY,
            _ => 0,
        }
    }

    /// Total frames by which this bus's raw wet path follows its input at `quality`.
    fn latency(self, quality: RenderQuality) -> usize {
        match (self, quality) {
            (Self::Empty, _) | (Self::Drive, RenderQuality::Live) => 0,
            (Self::Drive, RenderQuality::Offline) => MAX_OFFLINE_LATENCY,
            (Self::Delay | Self::Reverb, RenderQuality::Live) => LOOKAHEAD,
            (Self::Delay, RenderQuality::Offline) => {
                delay::Core::OFFLINE_LATENCY + SafetyLimiter::OFFLINE_LATENCY
            }
            (Self::Reverb, RenderQuality::Offline) => SafetyLimiter::OFFLINE_LATENCY,
        }
    }
}

#[inline]
fn delay_sample(line: &mut Line, sample: f64, delay: usize) -> f64 {
    if delay == 0 {
        return sample;
    }
    line.push(sample as f32);
    f64::from(line.at(delay + 1))
}

/// How a bus sounds in one frame.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sound {
    Asleep,
    Sounds,
    /// It sounds, and sleeps from the next frame.
    Last,
}

/// What the source half of a bus hands to its output half for one frame.
#[derive(Clone, Copy)]
struct SourceFrame {
    /// The input after its switch: the ducker's key when no track keys it.
    input: (f64, f64),
    wet: (f64, f64),
    sound: Sound,
}

/// What the output half needs to know about its source. It changes only
/// with the settings of a bus.
#[derive(Clone, Copy)]
struct Path {
    quality: RenderQuality,
    /// The live drive has a ceiling of its own and no lookahead.
    live_drive: bool,
    key_latency: usize,
    pad_frames: usize,
}

/// The first half of a bus: its input switch and its effect, with the sleep
/// that depends only on them.
struct Source {
    delay: delay::Core,
    reverb: reverb::Core,
    drive: distortion::Core,
    kind: Kind,
    /// The input switch, gliding so a switch does not click.
    input: Smoothed,
    quality: RenderQuality,
    pad_frames: usize,
    awake: bool,
    quiet: usize,
    slept: u64,
}

/// The second half of a bus: all that its effect's wet sound passes after it.
struct Output {
    ducker: Ducker,
    duck_amount: Smoothed,
    duck_threshold_db: Smoothed,
    bypass: bool,
    level: Smoothed,
    /// Whether the safety stage holds the return.
    limited: bool,
    limiter: SafetyLimiter,
    pad: [Line; 2],
    key_delay: [Line; 2],
}

struct Bus {
    source: Source,
    output: Output,
    settings: FxBus,
    cut: usize,
    pending: Option<FxBus>,
}

impl Source {
    fn new(quality: RenderQuality) -> Self {
        Self {
            delay: delay::Core::new(),
            reverb: reverb::Core::new(),
            drive: distortion::Core::new(),
            kind: Kind::Empty,
            input: Smoothed::with_time(1.0, 0.003),
            quality,
            pad_frames: 0,
            awake: false,
            quiet: 0,
            slept: 0,
        }
    }

    fn total_wet_latency(&self) -> usize {
        if self.kind == Kind::Empty {
            0
        } else {
            self.kind.latency(self.quality) + self.pad_frames
        }
    }

    fn silence(&mut self) {
        self.delay.clear();
        self.reverb.clear();
        self.drive.clear();
        self.awake = false;
        self.quiet = 0;
        self.slept = 0;
    }

    /// Start the effect at its settings, without a glide.
    fn settle_effect(&mut self) {
        match self.kind {
            Kind::Empty => {}
            Kind::Delay => self.delay.settle(),
            Kind::Reverb => self.reverb.settle(),
            Kind::Drive => self.drive.settle(),
        }
    }

    #[inline]
    fn ensure_awake(&mut self, fed: bool) -> bool {
        if self.awake {
            return true;
        }
        if !fed || self.kind == Kind::Empty {
            self.slept += 1;
            return false;
        }
        match self.kind {
            Kind::Delay => self.delay.skip(self.slept),
            Kind::Reverb => self.reverb.skip(self.slept, self.quality),
            Kind::Drive | Kind::Empty => {}
        }
        self.awake = true;
        self.quiet = 0;
        self.slept = 0;
        true
    }

    #[inline]
    fn process_effect(&mut self, left: f64, right: f64) -> (f64, f64) {
        match self.kind {
            Kind::Empty => (0.0, 0.0),
            Kind::Delay => self.delay.process_with_quality(left, right, self.quality),
            Kind::Reverb => self.reverb.process_with_quality(left, right, self.quality),
            Kind::Drive => self.drive.process_with_quality(left, right, self.quality),
        }
    }

    /// Count the quiet frames after one frame of the effect, and say whether
    /// the bus sleeps after it.
    #[inline]
    fn sleeps_after(&mut self, fed: bool) -> bool {
        let (activity, wait) = match self.kind {
            Kind::Delay => (
                self.delay.activity(),
                SLEEP_AFTER
                    + self.delay.silent_gap()
                    + MAX_OFFLINE_LATENCY.saturating_sub(self.kind.effect_latency(self.quality)),
            ),
            Kind::Reverb => (
                self.reverb.activity(),
                SLEEP_AFTER + self.total_wet_latency(),
            ),
            Kind::Drive => (
                self.drive.activity(),
                SLEEP_AFTER + self.total_wet_latency(),
            ),
            Kind::Empty => (0.0, SLEEP_AFTER),
        };
        if fed || activity > SILENCE {
            self.quiet = 0;
            false
        } else {
            self.quiet += 1;
            self.quiet > wait
        }
    }

    #[inline]
    fn gate_input(&mut self, left: f64, right: f64) -> (f64, f64, bool) {
        let gate = self.input.next();
        let (left, right) = (left * gate, right * gate);
        (left, right, left != 0.0 || right != 0.0)
    }

    /// The frames from a wet frame to the return lane's level for it.
    fn lane_offset(&self) -> isize {
        if self.quality == RenderQuality::Offline {
            -(self.kind.effect_latency(self.quality) as isize)
        } else {
            self.kind.latency(self.quality) as isize
        }
    }

    fn path(&self) -> Path {
        Path {
            quality: self.quality,
            live_drive: self.kind == Kind::Drive && self.quality == RenderQuality::Live,
            // The live effect taps already compensate for limiter lookahead.
            // Offline, the wet padding and dry delay put both on the same clock.
            key_latency: match self.quality {
                RenderQuality::Live => 0,
                RenderQuality::Offline => self.total_wet_latency(),
            },
            pad_frames: self.pad_frames,
        }
    }

    /// One frame of the bus's send through its effect. The caller silences
    /// the source after its last frame.
    #[inline]
    fn frame(&mut self, left: f64, right: f64) -> SourceFrame {
        let (left, right, fed) = self.gate_input(left, right);
        let input = (left, right);
        if !self.ensure_awake(fed) {
            return SourceFrame {
                input,
                wet: (0.0, 0.0),
                sound: Sound::Asleep,
            };
        }
        let wet = self.process_effect(left, right);
        let sound = if self.sleeps_after(fed) {
            Sound::Last
        } else {
            Sound::Sounds
        };
        SourceFrame { input, wet, sound }
    }
}

impl Output {
    fn new() -> Self {
        Self {
            ducker: Ducker::new(),
            duck_amount: Smoothed::new(0.0),
            duck_threshold_db: Smoothed::new(-27.0),
            bypass: false,
            level: Smoothed::with_time(0.0, 0.005),
            limited: true,
            limiter: SafetyLimiter::new(),
            pad: [
                Line::new(MAX_OFFLINE_LATENCY),
                Line::new(MAX_OFFLINE_LATENCY),
            ],
            key_delay: [
                Line::new(MAX_OFFLINE_LATENCY),
                Line::new(MAX_OFFLINE_LATENCY),
            ],
        }
    }

    fn silence(&mut self) {
        self.ducker.clear();
        self.limiter.clear();
        self.pad.iter_mut().for_each(Line::clear);
        self.key_delay.iter_mut().for_each(Line::clear);
    }

    /// The ducker's key as it arrives with the wet sound, `latency` frames
    /// later.
    #[inline]
    fn delay_key(&mut self, (left, right): (f64, f64), latency: usize) -> (f64, f64) {
        (
            delay_sample(&mut self.key_delay[0], left, latency),
            delay_sample(&mut self.key_delay[1], right, latency),
        )
    }

    /// One frame at its return level through the lookahead limiter and the
    /// padding: the left and right sound and the limiter's gain.
    #[inline]
    fn limit_and_align(
        &mut self,
        (wet_l, wet_r): (f64, f64),
        lane: Option<f64>,
        path: Path,
    ) -> (f64, f64, f64) {
        let level = match lane {
            Some(value) => {
                self.level.hold(value);
                value
            }
            None => self.level.next(),
        };
        let (lim_l, lim_r, lim_gain) = if path.live_drive {
            ceiling_with_gain(wet_l * level, wet_r * level, self.limited)
        } else {
            self.limiter
                .process_quality(wet_l * level, wet_r * level, self.limited, path.quality)
        };
        let aligned_l = delay_sample(&mut self.pad[0], lim_l, path.pad_frames);
        let aligned_r = delay_sample(&mut self.pad[1], lim_r, path.pad_frames);
        (aligned_l, aligned_r, lim_gain)
    }

    #[inline]
    fn duck_wet(&mut self, (key_l, key_r): (f64, f64)) -> (f64, f64) {
        let (duck_gain, raw_duck_gr) = self.ducker.gain_at(
            key_l,
            key_r,
            self.duck_amount.next(),
            self.duck_threshold_db.next(),
        );
        let duck_gr = if self.bypass { 0.0 } else { raw_duck_gr };
        (duck_gain, duck_gr)
    }

    /// One frame of the return: `(left, right, ducker_gr_db, limiter_gain)`.
    /// `key` is the key track's frame, and `lane` the return lane's level.
    /// The caller silences the output after the source's last frame.
    #[inline]
    fn frame(
        &mut self,
        source: SourceFrame,
        key: Option<(f64, f64)>,
        lane: Option<f64>,
        path: Path,
    ) -> (f64, f64, f64, f64) {
        let key = self.delay_key(key.unwrap_or(source.input), path.key_latency);
        if source.sound == Sound::Asleep {
            return (0.0, 0.0, 0.0, 1.0);
        }
        let (left, right, lim_gain) = self.limit_and_align(source.wet, lane, path);
        let (duck_gain, duck_gr) = self.duck_wet(key);
        (left * duck_gain, right * duck_gain, duck_gr, lim_gain)
    }
}

impl Bus {
    fn new(quality: RenderQuality) -> Self {
        Self {
            source: Source::new(quality),
            output: Output::new(),
            settings: FxBus::default(),
            cut: 0,
            pending: None,
        }
    }

    /// Take new settings. A different effect waits for a cut of the old
    /// one's tail while it still sounds.
    fn apply(&mut self, settings: &FxBus, bpm: f64, settle: bool) {
        let fresh = settle || !self.source.awake;
        let other = kind(&settings.module) != self.source.kind;
        if other && !fresh {
            self.pending = Some(*settings);
            if self.cut == 0 {
                self.cut = CUT;
            }
            return;
        }
        self.pending = None;
        if other {
            self.source.kind = kind(&settings.module);
            self.silence();
        }
        self.load(&settings.module, bpm);
        let (source, output) = (&mut self.source, &mut self.output);
        source.input.set(if settings.powered { 1.0 } else { 0.0 });
        output.level.set(f64::from(settings.return_level));
        output.limited = settings.limiter;
        if fresh {
            source.settle_effect();
            output.duck_amount.settle();
            output.duck_threshold_db.settle();
        }
        if settle {
            source.input.settle();
            output.level.settle();
        }
        self.settings = *settings;
    }

    /// Give the effect and its ducker the settings of `module`, to which they
    /// glide.
    fn load(&mut self, module: &Module, bpm: f64) {
        let (source, output) = (&mut self.source, &mut self.output);
        let compensation = match source.quality {
            RenderQuality::Live => LOOKAHEAD as f64,
            RenderQuality::Offline => 0.0,
        };
        let (amount, threshold, release);
        match module {
            Module::Empty => {
                output.duck_amount.set(0.0);
                output.duck_threshold_db.set(-27.0);
                output.bypass = true;
                return;
            }
            Module::EchoformDelay(delay) => {
                source.delay.set(delay, bpm, compensation);
                (amount, threshold) = (delay.duck_amount, delay.duck_threshold_db);
                (release, output.bypass) = (delay.duck_release, delay.bypass);
            }
            Module::AetherformReverb(reverb) => {
                source.reverb.set(reverb, compensation);
                (amount, threshold) = (reverb.duck_amount_percent, reverb.duck_threshold_db);
                (release, output.bypass) = (reverb.duck_release_ms, reverb.bypass);
            }
            Module::EmberformDrive(drive) => {
                source.drive.set(drive);
                (amount, threshold) = (drive.duck_amount_percent, drive.duck_threshold_db);
                (release, output.bypass) = (drive.duck_release_ms, drive.bypass);
            }
        }
        output.duck_amount.set(f64::from(amount) / 100.0);
        output.duck_threshold_db.set(f64::from(threshold));
        output.ducker.set_release(f64::from(release));
    }

    fn silence(&mut self) {
        self.source.silence();
        self.output.silence();
    }

    /// Sleep, end any cut, and take the effect that waited for the cut.
    fn sleep(&mut self, bpm: f64) {
        self.cut = 0;
        self.silence();
        if let Some(settings) = self.pending.take() {
            self.apply(&settings, bpm, false);
        }
    }

    fn clear_tail(&mut self) {
        if self.source.awake && self.cut == 0 {
            self.cut = CUT;
        }
    }

    fn duck_key(&self) -> u8 {
        self.settings.module.duck_key()
    }

    #[inline]
    fn apply_cut(&mut self, out: &mut (f64, f64, f64, f64), bpm: f64) -> bool {
        if self.cut == 0 {
            return true;
        }
        self.cut -= 1;
        if self.cut == 0 {
            self.sleep(bpm);
            return false;
        }
        let scale = self.cut as f64 / CUT as f64;
        out.0 *= scale;
        out.1 *= scale;
        true
    }

    #[inline]
    fn is_live_steady(&self) -> bool {
        self.source.awake && self.cut == 0 && self.source.pad_frames == 0
    }

    /// Returns `(left, right, ducker_gr_db, limiter_gain)`.
    #[inline]
    fn step_live_frame<const KIND: u8>(
        &mut self,
        left: f64,
        right: f64,
        key: Option<(f64, f64)>,
        bpm: f64,
    ) -> (f64, f64, f64, f64) {
        let (source, output) = (&mut self.source, &mut self.output);
        let (left, right, fed) = source.gate_input(left, right);
        let wet = match KIND {
            1 => source
                .delay
                .process_with_quality(left, right, RenderQuality::Live),
            2 => source
                .reverb
                .process_with_quality(left, right, RenderQuality::Live),
            _ => source
                .drive
                .process_with_quality(left, right, RenderQuality::Live),
        };
        // A steady live bus has no padding.
        let path = Path {
            quality: RenderQuality::Live,
            live_drive: KIND == 3,
            key_latency: 0,
            pad_frames: 0,
        };
        let (lim_l, lim_r, lim_gain) = output.limit_and_align(wet, None, path);
        let (duck_gain, duck_gr) = output.duck_wet(key.unwrap_or((left, right)));
        if source.sleeps_after(fed) {
            self.sleep(bpm);
        }
        (lim_l * duck_gain, lim_r * duck_gain, duck_gr, lim_gain)
    }

    /// Returns `(left, right, ducker_gr_db, limiter_gain)`.
    #[inline]
    fn process(
        &mut self,
        left: f64,
        right: f64,
        key: Option<(f64, f64)>,
        lane: Option<f64>,
        bpm: f64,
    ) -> (f64, f64, f64, f64) {
        let source = self.source.frame(left, right);
        let mut out = self.output.frame(source, key, lane, self.source.path());
        if source.sound == Sound::Asleep {
            return out;
        }
        if !self.apply_cut(&mut out, bpm) {
            return (0.0, 0.0, 0.0, 1.0);
        }
        if source.sound == Sound::Last {
            self.sleep(bpm);
        }
        out
    }
}

/// The four buses' return lanes resolved to output frames.
pub struct ReturnLanes {
    lanes: [Option<crate::automation::Envelope>; BUSES],
}

impl ReturnLanes {
    /// `None` when no bus has a return lane.
    pub(crate) fn new(
        lanes: &[Vec<crate::automation::Point>; BUSES],
        frames_per_tick: f64,
    ) -> Option<Self> {
        let lanes = std::array::from_fn(|bus| {
            crate::automation::Envelope::new(&lanes[bus], frames_per_tick)
        });
        lanes.iter().any(Option::is_some).then_some(Self { lanes })
    }

    fn at(&self, bus: usize, frame: u64) -> Option<f64> {
        self.lanes[bus]
            .as_ref()
            .map(|lane| f64::from(lane.at(frame)))
    }
}

/// The return lanes, the block's first song frame, and an optional loop.
pub type Lanes<'a> = Option<(&'a ReturnLanes, u64, Option<[u64; 2]>)>;

struct ReturnInputs<'a> {
    sends: Option<&'a [f32]>,
    keys: crate::ducker::Keys<'a>,
    lanes: Lanes<'a>,
    solo_mask: u8,
}

fn lane_at(lanes: Lanes<'_>, bus: usize, frame: usize, offset: isize) -> Option<f64> {
    lanes.and_then(|(lanes, first, loop_region)| {
        let shifted = first as isize + frame as isize + offset;
        let mut at = shifted.max(0) as u64;
        if let Some([start, end]) = loop_region.filter(|[start, end]| start < end)
            && at >= end
        {
            at = start + (at - end) % (end - start);
        }
        lanes.at(bus, at)
    })
}

#[derive(Clone, Copy)]
struct BusMeterAcc {
    peak_l: f64,
    peak_r: f64,
    sum_sq_l: f64,
    sum_sq_r: f64,
    duck_gr_db: f64,
    min_lim_gain: f64,
}

impl BusMeterAcc {
    const fn new() -> Self {
        Self {
            peak_l: 0.0,
            peak_r: 0.0,
            sum_sq_l: 0.0,
            sum_sq_r: 0.0,
            duck_gr_db: 0.0,
            min_lim_gain: 1.0,
        }
    }

    #[inline]
    fn record(&mut self, l: f64, r: f64, duck_gr: f64, lim_gain: f64) {
        self.peak_l = self.peak_l.max(l.abs());
        self.peak_r = self.peak_r.max(r.abs());
        self.sum_sq_l += l * l;
        self.sum_sq_r += r * r;
        self.duck_gr_db = self.duck_gr_db.max(duck_gr);
        self.min_lim_gain = self.min_lim_gain.min(lim_gain);
    }

    fn finish(self, frames: usize, tail_active: bool) -> FxBusMeterReading {
        let n = frames.max(1) as f64;
        let limiter_gr_db = if self.min_lim_gain < 1.0 {
            (-gain_to_db(self.min_lim_gain) as f32).max(0.0)
        } else {
            0.0
        };
        FxBusMeterReading {
            peak_l: self.peak_l as f32,
            peak_r: self.peak_r as f32,
            rms_l: (self.sum_sq_l / n).sqrt() as f32,
            rms_r: (self.sum_sq_r / n).sqrt() as f32,
            ducker_gr_db: self.duck_gr_db as f32,
            limiter_gr_db,
            tail_active,
        }
    }
}

/// Runs the buses over blocks of the mix. Its state carries from one block
/// to the next.
pub struct ReturnsProcessor {
    control: Option<(Arc<MasterControl>, u64, [u64; BUSES])>,
    bpm: f64,
    quality: RenderQuality,
    dry_latency: usize,
    dry_delay: [Line; 2],
    buses: Box<[Bus; BUSES]>,
}

impl ReturnsProcessor {
    /// Offline processor at `RenderQuality::Offline` with integer dry PDC.
    pub fn new(settings: &FxBuses, bpm: f64) -> Self {
        Self::with_quality(settings, bpm, RenderQuality::Offline)
    }

    fn with_quality(settings: &FxBuses, bpm: f64, quality: RenderQuality) -> Self {
        super::prepare_tables(quality);
        let mut buses: Box<[Bus; BUSES]> = Box::new(std::array::from_fn(|_| Bus::new(quality)));
        for (bus, settings) in buses.iter_mut().zip(&settings.buses) {
            bus.apply(settings, bpm, true);
        }
        let dry_latency = match quality {
            RenderQuality::Live => 0,
            RenderQuality::Offline => buses
                .iter()
                .map(|b| b.source.kind.latency(quality))
                .max()
                .unwrap_or(0),
        };
        for bus in buses.iter_mut() {
            bus.source.pad_frames = if bus.source.kind == Kind::Empty {
                0
            } else {
                dry_latency.saturating_sub(bus.source.kind.latency(quality))
            };
        }
        Self {
            control: None,
            bpm,
            quality,
            dry_latency,
            dry_delay: [
                Line::new(MAX_OFFLINE_LATENCY),
                Line::new(MAX_OFFLINE_LATENCY),
            ],
            buses,
        }
    }

    /// Live processor (`RenderQuality::Live`, 0 integer dry PDC) taking updates from `control`.
    pub fn live(control: Arc<MasterControl>, bpm: f64) -> Self {
        let mut seen = 0;
        let settings = control
            .poll_returns(&mut seen)
            .unwrap_or_else(|| control.returns());
        let mut processor = Self::with_quality(&settings, bpm, RenderQuality::Live);
        let clears = std::array::from_fn(|bus| control.tail_clears(bus));
        processor.control = Some((control, seen, clears));
        processor
    }

    /// Constant integer dry-path latency compensation in frames (`0` in Live).
    pub fn latency_samples(&self) -> usize {
        self.dry_latency
    }

    fn key_slots(&self, keys: &crate::ducker::Keys) -> [KeySlot; BUSES] {
        std::array::from_fn(|bus| KeySlot::new(keys, self.buses[bus].duck_key()))
    }

    /// Whether any bus still sounds.
    pub fn ringing(&self) -> bool {
        self.buses.iter().any(|bus| bus.source.awake)
    }

    fn poll(&mut self) {
        let Some((control, seen, clears)) = &mut self.control else {
            return;
        };
        if let Some(settings) = control.poll_returns(seen) {
            for (bus, settings) in self.buses.iter_mut().zip(&settings.buses) {
                bus.apply(settings, self.bpm, false);
            }
        }
        for (index, bus) in self.buses.iter_mut().enumerate() {
            let count = control.tail_clears(index);
            if count != clears[index] {
                clears[index] = count;
                bus.clear_tail();
            }
        }
    }

    fn publish_meters(&self, stats: &[BusMeterAcc; BUSES], frames: usize) {
        let Some((control, ..)) = &self.control else {
            return;
        };
        for (index, acc) in stats.iter().enumerate() {
            control.publish_fx_meter(index, acc.finish(frames, self.buses[index].source.awake));
        }
    }

    /// Add the returns to an interleaved stereo block of the dry mix.
    pub fn process(&mut self, block: &mut [f32], sends: Option<&[f32]>) {
        self.process_keyed(block, sends, crate::ducker::Keys::NONE);
    }

    /// `process` with the key tracks of the block, which the duckers whose
    /// key names a track follow.
    pub fn process_keyed(
        &mut self,
        block: &mut [f32],
        sends: Option<&[f32]>,
        keys: crate::ducker::Keys,
    ) {
        self.process_at(block, sends, keys, None);
    }

    /// `process_keyed` with the buses' return lanes from the block's frame.
    pub fn process_at(
        &mut self,
        block: &mut [f32],
        sends: Option<&[f32]>,
        keys: crate::ducker::Keys,
        lanes: Lanes,
    ) {
        self.poll();
        let solo_mask = self.control.as_ref().map_or(0, |(c, ..)| c.fx_solo_mask());
        let frames = block.len() / 2;
        let mut meters = [BusMeterAcc::new(); BUSES];
        if sends.is_some() || self.ringing() {
            let inputs = ReturnInputs {
                sends,
                keys,
                lanes,
                solo_mask,
            };
            let mut slots = self.key_slots(&keys);
            let mut sum = [[0.0_f64; 2]; CHUNK];
            for (number, chunk) in block.as_chunks_mut::<2>().0.chunks_mut(CHUNK).enumerate() {
                self.seed_chunk(chunk, &mut sum, solo_mask);
                self.accumulate_chunk(
                    number * CHUNK,
                    &inputs,
                    &mut slots,
                    &mut meters,
                    &mut sum[..chunk.len()],
                );
                for (out, sum) in chunk.iter_mut().zip(&sum) {
                    *out = [sum[0] as f32, sum[1] as f32];
                }
            }
        } else {
            self.process_idle(block, frames, solo_mask);
        }
        self.publish_meters(&meters, frames);
    }

    fn seed_chunk(&mut self, chunk: &[[f32; 2]], sum: &mut [[f64; 2]; CHUNK], solo_mask: u8) {
        for (out, sum) in chunk.iter().zip(sum) {
            let dry = if self.dry_latency > 0 {
                [
                    delay_sample(&mut self.dry_delay[0], f64::from(out[0]), self.dry_latency),
                    delay_sample(&mut self.dry_delay[1], f64::from(out[1]), self.dry_latency),
                ]
            } else {
                [f64::from(out[0]), f64::from(out[1])]
            };
            *sum = if solo_mask == 0 { dry } else { [0.0, 0.0] };
        }
    }

    fn accumulate_chunk(
        &mut self,
        first: usize,
        inputs: &ReturnInputs<'_>,
        slots: &mut [KeySlot; BUSES],
        meters: &mut [BusMeterAcc; BUSES],
        sum: &mut [[f64; 2]],
    ) {
        for index in 0..BUSES {
            if self.buses[index].source.kind == Kind::Empty && !self.buses[index].source.awake {
                self.buses[index].source.slept += sum.len() as u64;
                continue;
            }
            let audible = inputs.solo_mask == 0 || (inputs.solo_mask & (1 << index)) != 0;
            let ctx = LiveChunkCtx {
                index,
                first,
                inputs,
                audible,
                bpm: self.bpm,
            };
            let done = self.try_live_chunk(&mut slots[index], &mut meters[index], sum, ctx);
            for (at, sum) in sum.iter_mut().enumerate().skip(done) {
                let (l, r, duck_gr, lim_gain) = self.bus_frame(
                    index,
                    first + at,
                    inputs.sends,
                    &inputs.keys,
                    &mut slots[index],
                    inputs.lanes,
                );
                meters[index].record(l, r, duck_gr, lim_gain);
                if audible {
                    sum[0] += l;
                    sum[1] += r;
                }
            }
        }
    }

    fn try_live_chunk(
        &mut self,
        slot: &mut KeySlot,
        meter: &mut BusMeterAcc,
        sum: &mut [[f64; 2]],
        ctx: LiveChunkCtx<'_>,
    ) -> usize {
        let bus = &mut self.buses[ctx.index];
        if self.quality != RenderQuality::Live
            || ctx.inputs.lanes.is_some()
            || !bus.is_live_steady()
        {
            return 0;
        }
        match bus.source.kind {
            Kind::Delay => process_live_chunk::<1>(bus, slot, meter, sum, ctx),
            Kind::Reverb => process_live_chunk::<2>(bus, slot, meter, sum, ctx),
            Kind::Drive => process_live_chunk::<3>(bus, slot, meter, sum, ctx),
            Kind::Empty => 0,
        }
    }

    fn process_idle(&mut self, block: &mut [f32], frames: usize, solo_mask: u8) {
        self.sleep_through(frames);
        if self.dry_latency > 0 {
            for out in block.as_chunks_mut::<2>().0.iter_mut() {
                out[0] = delay_sample(&mut self.dry_delay[0], f64::from(out[0]), self.dry_latency)
                    as f32;
                out[1] = delay_sample(&mut self.dry_delay[1], f64::from(out[1]), self.dry_latency)
                    as f32;
            }
        } else if solo_mask != 0 {
            block.fill(0.0);
        }
    }

    /// One frame of bus `index`: its send, key, and return lane.
    #[inline]
    fn bus_frame(
        &mut self,
        index: usize,
        frame: usize,
        sends: Option<&[f32]>,
        keys: &crate::ducker::Keys,
        slot: &mut KeySlot,
        lanes: Lanes,
    ) -> (f64, f64, f64, f64) {
        let bpm = self.bpm;
        let bus = &mut self.buses[index];
        let (left, right) = send_pair(sends, frame, index);
        let key = slot.frame(keys, bus.duck_key(), frame);
        let lane = lane_at(lanes, index, frame, bus.source.lane_offset());
        bus.process(left, right, key, lane, bpm)
    }

    #[inline]
    fn frame(
        &mut self,
        frame: usize,
        sends: Option<&[f32]>,
        keys: &crate::ducker::Keys,
        slots: &mut [KeySlot; BUSES],
        lanes: Lanes,
    ) -> [(f64, f64, f64, f64); BUSES] {
        let mut returns = [(0.0, 0.0, 0.0, 0.0); BUSES];
        for (index, out) in returns.iter_mut().enumerate() {
            *out = self.bus_frame(index, frame, sends, keys, &mut slots[index], lanes);
        }
        returns
    }

    fn sleep_through(&mut self, frames: usize) {
        for bus in self.buses.iter_mut() {
            bus.source.slept += frames as u64;
        }
    }

    /// Each bus's return alone, for an export in parts.
    pub fn split(
        &mut self,
        returns: &mut [f32],
        sends: Option<&[f32]>,
        keys: crate::ducker::Keys,
        lanes: Lanes,
    ) {
        self.poll();
        returns.fill(0.0);
        let frames = returns.len() / (2 * BUSES);
        let mut meters = [BusMeterAcc::new(); BUSES];
        if sends.is_none() && !self.ringing() {
            self.sleep_through(frames);
            self.publish_meters(&meters, frames);
            return;
        }
        let mut slots = self.key_slots(&keys);
        for (frame, out) in returns
            .as_chunks_mut::<{ 2 * BUSES }>()
            .0
            .iter_mut()
            .enumerate()
        {
            let bus_frames = self.frame(frame, sends, &keys, &mut slots, lanes);
            for (index, (out_ch, (l, r, duck_gr, lim_gr))) in out
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .zip(bus_frames)
                .enumerate()
            {
                meters[index].record(l, r, duck_gr, lim_gr);
                *out_ch = [l as f32, r as f32];
            }
        }
        self.publish_meters(&meters, frames);
    }
}

struct LiveChunkCtx<'a> {
    index: usize,
    first: usize,
    inputs: &'a ReturnInputs<'a>,
    audible: bool,
    bpm: f64,
}

#[inline]
fn send_pair(sends: Option<&[f32]>, frame: usize, index: usize) -> (f64, f64) {
    match sends {
        Some(sends) => {
            let at = frame * 2 * BUSES + index * 2;
            (f64::from(sends[at]), f64::from(sends[at + 1]))
        }
        None => (0.0, 0.0),
    }
}

fn process_live_chunk<const KIND: u8>(
    bus: &mut Bus,
    slot: &mut KeySlot,
    meter: &mut BusMeterAcc,
    sum: &mut [[f64; 2]],
    ctx: LiveChunkCtx<'_>,
) -> usize {
    let duck_key = bus.duck_key();
    for (at, out) in sum.iter_mut().enumerate() {
        let frame = ctx.first + at;
        let (left, right) = send_pair(ctx.inputs.sends, frame, ctx.index);
        let key = slot.frame(&ctx.inputs.keys, duck_key, frame);
        let (l, r, duck_gr, lim_gain) = bus.step_live_frame::<KIND>(left, right, key, ctx.bpm);
        meter.record(l, r, duck_gr, lim_gain);
        if ctx.audible {
            out[0] += l;
            out[1] += r;
        }
        if !bus.source.awake || bus.cut != 0 {
            return at + 1;
        }
    }
    sum.len()
}

struct KeySlot {
    key: u8,
    slot: Option<Option<usize>>,
}

impl KeySlot {
    fn new(keys: &crate::ducker::Keys, key: u8) -> Self {
        Self {
            key,
            slot: keys.slot(key),
        }
    }

    fn frame(&mut self, keys: &crate::ducker::Keys, key: u8, frame: usize) -> Option<(f64, f64)> {
        if key != self.key {
            *self = Self::new(keys, key);
        }
        self.slot.map(|slot| {
            let (left, right) = keys.frame(slot, frame);
            (f64::from(left), f64::from(right))
        })
    }
}

mod stages;
pub(crate) use stages::{DryStage, OutputStage, ReturnBlock, SourceStage, Stages};

#[cfg(test)]
mod tests;
