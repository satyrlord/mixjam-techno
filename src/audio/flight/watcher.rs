use super::*;

/// One channel's level and spectral flatness over a window.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct Reading {
    pub(crate) rms_dbfs: f32,
    pub(crate) flatness: f32,
}

impl Reading {
    pub(crate) fn noisy(&self) -> bool {
        self.rms_dbfs > NOISE_RMS_DBFS && self.flatness > NOISE_FLATNESS
    }
}

/// Measures the level and the spectral flatness of each channel of a
/// window, from an averaged power spectrum of half-overlapping Hann
/// segments of about 40 ms.
pub(crate) struct Detector {
    sample_rate: u32,
    channels: usize,
    window: Vec<f32>,
    real: Vec<f32>,
    imaginary: Vec<f32>,
    /// The transform's factors: cos and sin of -2 pi k / size, k < size / 2.
    twiddles: Vec<(f32, f32)>,
    power: Vec<f64>,
}

impl Detector {
    pub(crate) fn new(sample_rate: u32, channels: u16) -> Self {
        let size = (sample_rate as usize / 24)
            .next_power_of_two()
            .clamp(256, 16_384);
        let window = crate::fft::hann_window(size);
        Self {
            sample_rate,
            channels: usize::from(channels.max(1)),
            window,
            real: vec![0.0; size],
            imaginary: vec![0.0; size],
            twiddles: crate::fft::twiddles(size),
            power: vec![0.0; size / 2 + 1],
        }
    }

    /// The samples of one window at this rate and channel count.
    pub(crate) fn window_samples(&self) -> usize {
        (f64::from(self.sample_rate) * WINDOW_SECONDS) as usize * self.channels
    }

    /// A reading of each channel of `interleaved`.
    pub(crate) fn read(&mut self, interleaved: &[f32]) -> Vec<Reading> {
        (0..self.channels)
            .map(|channel| self.read_channel(interleaved, channel))
            .collect()
    }

    fn read_channel(&mut self, interleaved: &[f32], channel: usize) -> Reading {
        let frames = interleaved.len() / self.channels;
        let channels = self.channels;
        let sample = |frame: usize| clean_sample(interleaved[frame * channels + channel]);
        let rms_dbfs = channel_rms_dbfs(frames, sample);
        let size = self.window.len();
        let mut segments = 0;
        self.power.fill(0.0);
        let mut start = 0;
        while start + size <= frames {
            for n in 0..size {
                self.real[n] = sample(start + n) * self.window[n];
                self.imaginary[n] = 0.0;
            }
            crate::fft::fft(&mut self.real, &mut self.imaginary, &self.twiddles);
            for (bin, power) in self.power.iter_mut().enumerate() {
                *power +=
                    f64::from(self.real[bin]).powi(2) + f64::from(self.imaginary[bin]).powi(2);
            }
            segments += 1;
            start += size / 2;
        }
        let flatness = channel_flatness(self.sample_rate, size, segments, &self.power);
        Reading { rms_dbfs, flatness }
    }
}

fn clean_sample(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn channel_rms_dbfs(frames: usize, sample: impl Fn(usize) -> f32) -> f32 {
    let energy: f64 = (0..frames)
        .map(|frame| f64::from(sample(frame)).powi(2))
        .sum();
    let rms = (energy / frames.max(1) as f64).sqrt();
    if rms > 0.0 {
        (20.0 * rms.log10()) as f32
    } else {
        f32::NEG_INFINITY
    }
}

fn channel_flatness(sample_rate: u32, size: usize, segments: usize, power: &[f64]) -> f32 {
    let hertz_per_bin = f64::from(sample_rate) / size as f64;
    let low = ((FLAT_LOW_HZ / hertz_per_bin).ceil() as usize).max(1);
    let high =
        ((FLAT_HIGH_HZ.min(0.45 * f64::from(sample_rate)) / hertz_per_bin) as usize).min(size / 2);
    if segments == 0 || high <= low {
        return 0.0;
    }
    let bins = &power[low..=high];
    let mean = bins.iter().sum::<f64>() / bins.len() as f64;
    if mean <= 1e-30 {
        return 0.0;
    }
    let log_mean = bins
        .iter()
        .map(|power| (power + mean * 1e-12).ln())
        .sum::<f64>()
        / bins.len() as f64;
    (log_mean.exp() / mean) as f32
}

/// One entry of the audio event log.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Event {
    pub(crate) unix_ms: u64,
    pub(crate) local_time: String,
    pub(crate) kind: &'static str,
    pub(crate) text: String,
}

/// Device opens, replacements, fallbacks, stream errors, faults, and
/// captures of this process. It outlives each output.
static EVENTS: Mutex<VecDeque<Event>> = Mutex::new(VecDeque::new());

/// Add an event to the log. Not for the data callback: it allocates.
pub(crate) fn log(kind: &'static str, text: impl Into<String>) {
    let event = Event {
        unix_ms: unix_ms(),
        local_time: local_time().1,
        kind,
        text: text.into(),
    };
    if let Ok(mut events) = EVENTS.lock() {
        if events.len() == MAX_EVENTS {
            events.pop_front();
        }
        events.push_back(event);
    }
}

pub(crate) fn events() -> Vec<Event> {
    EVENTS
        .lock()
        .map(|events| events.iter().cloned().collect())
        .unwrap_or_default()
}

/// The song's side of a capture: where the data folder is, and what the
/// session was doing.
#[derive(Clone, Debug)]
pub(crate) struct Context {
    pub(crate) data_root: PathBuf,
    pub(crate) state: Value,
}

/// The session's latest context, for an automatic capture.
static CONTEXT: Mutex<Option<(Instant, Context)>> = Mutex::new(None);

/// Publish the session's context for an automatic capture, at most once
/// in `every`. `make` runs only when the context is due.
pub(crate) fn publish_context(every: Duration, make: impl FnOnce() -> Context) {
    let Ok(mut published) = CONTEXT.lock() else {
        return;
    };
    if published
        .as_ref()
        .is_some_and(|(at, _)| at.elapsed() < every)
    {
        return;
    }
    *published = Some((Instant::now(), make()));
}

fn published_context() -> Option<(Duration, Context)> {
    CONTEXT
        .lock()
        .ok()?
        .as_ref()
        .map(|(at, context)| (at.elapsed(), context.clone()))
}

/// The folder of the latest automatic capture, or why it failed, until the
/// session reports it.
static AUTOMATIC: Mutex<Option<Result<PathBuf, String>>> = Mutex::new(None);

pub(crate) fn take_automatic() -> Option<Result<PathBuf, String>> {
    AUTOMATIC.lock().ok()?.take()
}

/// When the last automatic capture was scheduled, for the rate limit.
static LAST_AUTOMATIC: Mutex<Option<Instant>> = Mutex::new(None);

/// Whether an automatic capture may be scheduled `now`; if so, remember it.
pub(super) fn allow_automatic(last: &mut Option<Instant>, now: Instant) -> bool {
    if last.is_some_and(|last| now.duration_since(last) < AUTO_INTERVAL) {
        return false;
    }
    *last = Some(now);
    true
}

/// A saved capture: its folder and its `state.json`.
#[derive(Clone, Debug)]
pub(crate) struct Saved {
    pub(crate) folder: PathBuf,
    pub(crate) state: Value,
}

/// Save a capture of `flight` under `data_root/diagnostics`. `device`
/// describes the output; `context` the session, if one is known.
pub(crate) fn save(
    flight: &Flight,
    device: Value,
    reason: &str,
    data_root: &Path,
    context: Option<(Duration, Value)>,
) -> Result<Saved, String> {
    let channels = usize::from(flight.channels.max(1));
    let rate = flight.sample_rate;
    let mut device_samples = Vec::new();
    let mut source_samples = Vec::new();
    flight.ring.copy(
        CAPTURE_SECONDS * rate as usize * channels,
        channels,
        &mut device_samples,
        Some(&mut source_samples),
    );
    let (stamp, local) = local_time();
    let folder = new_folder(&data_root.join("diagnostics"), &stamp)?;
    write_wav(
        &folder.join("device.wav"),
        &device_samples,
        flight.channels,
        rate,
    )?;
    write_wav(
        &folder.join("source.wav"),
        &source_samples,
        flight.channels,
        rate,
    )?;
    let state = capture_state_json(flight, device, reason, local, &device_samples, context);
    write_state_file(&folder, &state)?;
    log("capture", format!("{reason}: saved {}", folder.display()));
    Ok(Saved { folder, state })
}

fn capture_state_json(
    flight: &Flight,
    device: Value,
    reason: &str,
    local: String,
    device_samples: &[f32],
    context: Option<(Duration, Value)>,
) -> Value {
    let channels = usize::from(flight.channels.max(1));
    let rate = flight.sample_rate;
    let mut detector = Detector::new(rate, flight.channels);
    let tail = device_samples
        .len()
        .saturating_sub(detector.window_samples());
    let readings = detector.read(&device_samples[tail..]);
    let frames = device_samples.len() / channels;
    let (context_age, session) = unpack_session_context(context);
    let watcher_readings = flight_watcher_readings(flight);
    json!({
        "reason": reason,
        "captured_at": local,
        "captured_unix_ms": unix_ms(),
        "application_version": crate::APP_VERSION,
        "session": session,
        "session_age_ms": context_age,
        "device": device,
        "callback": flight.counters(),
        "last_half_second": readings,
        "watcher_readings": watcher_readings,
        "noise_thresholds": {
            "rms_dbfs": NOISE_RMS_DBFS,
            "flatness": NOISE_FLATNESS,
            "band_hz": [FLAT_LOW_HZ, FLAT_HIGH_HZ],
            "windows": NOISE_WINDOWS,
            "window_seconds": WINDOW_SECONDS,
        },
        "events": events(),
        "files": {
            "device.wav": "What the callback wrote to the device, after non-finite samples became silence, read back as 32-bit float.",
            "source.wav": "What the device mixer gave the callback, before that; a non-finite sample stays as it was.",
            "frames": frames,
            "channels": flight.channels,
            "seconds": frames as f64 / f64::from(rate.max(1)),
        },
        "not_recorded": [
            "The negotiated device buffer capacity: the audio library does not report it.",
            "What the system mixer and the driver do after the callback.",
            "Physical underruns: late_callbacks compares fill time with frames/sample rate, \
             not the measured callback cadence.",
            "Per-track levels and the samples of each clip.",
            "Device channels after the first two.",
        ],
    })
}

fn unpack_session_context(context: Option<(Duration, Value)>) -> (Option<u64>, Value) {
    match context {
        Some((age, session)) => (Some(age.as_millis() as u64), session),
        None => (None, Value::Null),
    }
}

fn flight_watcher_readings(flight: &Flight) -> Value {
    match flight.readings.lock() {
        Ok(readings) => json!(&*readings),
        Err(_) => json!([]),
    }
}

fn write_state_file(folder: &Path, state: &Value) -> Result<(), String> {
    let mut bytes = serde_json::to_vec_pretty(state).map_err(|error| error.to_string())?;
    bytes.push(b'\n');
    std::fs::write(folder.join("state.json"), bytes)
        .map_err(|error| format!("Cannot write the capture state: {error}"))
}

/// A new folder `stamp` in `parent`, or `stamp-2` and so on if it exists.
fn new_folder(parent: &Path, stamp: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(parent)
        .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    for attempt in 1..1000 {
        let name = if attempt == 1 {
            stamp.to_owned()
        } else {
            format!("{stamp}-{attempt}")
        };
        let folder = parent.join(name);
        match std::fs::create_dir(&folder) {
            Ok(()) => return Ok(folder),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Cannot create {}: {error}", folder.display())),
        }
    }
    Err(format!(
        "Cannot create a capture folder in {}.",
        parent.display()
    ))
}

fn write_wav(path: &Path, samples: &[f32], channels: u16, sample_rate: u32) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: channels.max(1),
        sample_rate: sample_rate.max(1),
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let error = |error: hound::Error| format!("Cannot write {}: {error}", path.display());
    let mut writer = hound::WavWriter::create(path, spec).map_err(error)?;
    for &sample in samples {
        writer.write_sample(sample).map_err(error)?;
    }
    writer.finalize().map_err(error)
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}

/// The local time as a folder name and as ISO 8601 text.
#[cfg(windows)]
fn local_time() -> (String, String) {
    // SAFETY: GetLocalTime only fills the returned structure.
    let time = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    (
        format!(
            "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
            time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond
        ),
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}",
            time.wYear,
            time.wMonth,
            time.wDay,
            time.wHour,
            time.wMinute,
            time.wSecond,
            time.wMilliseconds
        ),
    )
}

#[cfg(not(windows))]
fn local_time() -> (String, String) {
    let millis = unix_ms();
    (
        format!("unix-{}", millis / 1000),
        format!("unix-ms {millis}"),
    )
}

/// Stops the watcher thread after it saves any pending capture.
pub(crate) struct Watch {
    stop: Arc<AtomicBool>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Watch `flight` for faults on a thread of its own. `device` describes the
/// output for an automatic capture.
pub(crate) fn watch(
    flight: Arc<Flight>,
    device: impl Fn() -> Value + Send + 'static,
) -> Option<Watch> {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    std::thread::Builder::new()
        .name("playback watcher".into())
        .spawn(move || run_watcher_loop(flight, stopped, device))
        .ok()
        .map(|_| Watch { stop })
}

fn run_watcher_loop(flight: Arc<Flight>, stopped: Arc<AtomicBool>, device: impl Fn() -> Value) {
    let mut watcher = Watcher::new(&flight, &LAST_AUTOMATIC);
    loop {
        std::thread::sleep(WATCH_PERIOD);
        let stopping = stopped.load(Ordering::Relaxed);
        if let Some(reason) = watcher.check(&flight, Instant::now(), stopping) {
            record_automatic_capture(&flight, device(), &reason);
        }
        if stopping {
            break;
        }
    }
}

fn record_automatic_capture(flight: &Flight, device: Value, reason: &str) {
    let (age, context) = match published_context() {
        Some((age, context)) => (Some((age, context.state)), context.data_root),
        None => (None, crate::project_io::data_root()),
    };
    let result = save(flight, device, reason, &context, age).map(|saved| saved.folder);
    if let Err(error) = &result {
        log("capture", format!("{reason}: {error}"));
    }
    if let Ok(mut automatic) = AUTOMATIC.lock() {
        *automatic = Some(result);
    }
}

/// The watcher's state between looks.
pub(super) struct Watcher {
    /// When the last automatic capture was scheduled, shared by the
    /// watchers of all outputs of the process.
    last: &'static Mutex<Option<Instant>>,
    detector: Detector,
    recent: Vec<f32>,
    /// Published sample position at the last look, and the duration of
    /// consecutive noisy audio in samples, including the initial window.
    written: u64,
    noisy_samples: u64,
    non_finite: u64,
    stream_errors: u64,
    /// A fault and when its capture is due.
    pub(super) pending: Option<(Instant, String)>,
}

impl Watcher {
    pub(super) fn new(flight: &Flight, last: &'static Mutex<Option<Instant>>) -> Self {
        Self {
            last,
            detector: Detector::new(flight.sample_rate, flight.channels),
            recent: Vec::new(),
            written: 0,
            noisy_samples: 0,
            non_finite: 0,
            stream_errors: 0,
            pending: None,
        }
    }

    /// Look at the newest window. Returns the reason for a capture that is
    /// due now. When stopping, return pending evidence without the delay.
    pub(super) fn check(
        &mut self,
        flight: &Flight,
        now: Instant,
        stopping: bool,
    ) -> Option<String> {
        let samples = self.detector.window_samples();
        let end = flight.ring.copy(
            samples,
            usize::from(flight.channels),
            &mut self.recent,
            None,
        );
        let advance = end.saturating_sub(self.written);
        self.written = end;
        let faults = [
            self.check_noise(flight, samples, advance),
            self.check_non_finite(flight),
            self.check_stream_errors(flight),
        ];
        let mut capture = None;
        for fault in faults.into_iter().flatten() {
            log("fault", fault.clone());
            capture = Some(fault);
        }
        if let Some(fault) = capture {
            self.schedule_capture(fault, now);
        }
        match &self.pending {
            Some((due, _)) if stopping || now >= *due => {
                self.pending.take().map(|(_, reason)| reason)
            }
            _ => None,
        }
    }

    fn check_noise(&mut self, flight: &Flight, samples: usize, advance: u64) -> Option<String> {
        // A stalled stream supplies no new evidence. A gap larger than a
        // window also breaks the run: the intervening audio was not read.
        if advance == 0 {
            self.noisy_samples = 0;
            return None;
        }
        if advance > samples as u64 {
            self.noisy_samples = 0;
        }
        // A window that the ring cannot fill yet is no reading.
        if self.recent.len() != samples {
            return None;
        }
        let readings = self.detector.read(&self.recent);
        let noisy = loudest_noisy(&readings);
        if let Ok(mut latest) = flight.readings.lock() {
            *latest = readings;
        }
        let required = samples as u64 + samples as u64 / 2 * u64::from(NOISE_WINDOWS - 1);
        let prev = self.noisy_samples;
        self.noisy_samples = next_noisy_samples(prev, noisy.is_some(), samples as u64, advance);
        let reading = noisy?;
        (prev < required && self.noisy_samples >= required).then(|| {
            format!(
                "Sustained broadband noise in the output: {:.1} dBFS RMS, \
                 spectral flatness {:.2}",
                reading.rms_dbfs, reading.flatness
            )
        })
    }

    fn check_non_finite(&mut self, flight: &Flight) -> Option<String> {
        let non_finite = flight.non_finite.load(Ordering::Relaxed);
        if non_finite <= self.non_finite {
            return None;
        }
        let added = non_finite - self.non_finite;
        self.non_finite = non_finite;
        Some(format!(
            "{added} non-finite samples from the mixer were written as silence"
        ))
    }

    fn check_stream_errors(&mut self, flight: &Flight) -> Option<String> {
        let errors = flight.stream_errors.load(Ordering::Relaxed);
        if errors <= self.stream_errors {
            return None;
        }
        self.stream_errors = errors;
        Some("The audio stream reported an error".to_owned())
    }

    fn schedule_capture(&mut self, fault: String, now: Instant) {
        let allowed = self.pending.is_none()
            && self
                .last
                .lock()
                .is_ok_and(|mut last| allow_automatic(&mut last, now));
        if allowed {
            self.pending = Some((now + AUTO_DELAY, format!("Automatic: {fault}")));
        }
    }
}

fn loudest_noisy(readings: &[Reading]) -> Option<Reading> {
    readings
        .iter()
        .copied()
        .filter(Reading::noisy)
        .reduce(|loudest, reading| {
            if loudest.rms_dbfs >= reading.rms_dbfs {
                loudest
            } else {
                reading
            }
        })
}

fn next_noisy_samples(previous: u64, noisy: bool, samples: u64, advance: u64) -> u64 {
    if !noisy {
        0
    } else if previous == 0 {
        samples
    } else {
        previous.saturating_add(advance)
    }
}
