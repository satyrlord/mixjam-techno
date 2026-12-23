use super::adaa::*;
use super::*;
use crate::fx::oversample::{
    BATCH, BATCH_8X, BatchDown8x, BatchUp8x, MEMORY, StereoDownsampler2x, StereoUpsampler2x,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DriveMode {
    Offline8x,
    Live2x,
    LiveOff,
}

/// A drive's settings, ready for the audio thread at the mix rate.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Run {
    mode: DriveMode,
    gain: f64,
    inverse: f64,
    character: f64,
    mix: f64,
    output: f64,
    focus: [Coefficients; 2],
    blocker: f64,
    /// The poles of the matching and the level detectors.
    poles: [f64; 2],
    /// The copy's matching gain, from and to.
    copy: [f64; 2],
    /// The output's matching gain, from and to.
    level: [f64; 2],
}

impl Run {
    #[cfg(test)]
    pub(crate) fn new(drive: &Drive) -> Self {
        Self::with_quality(drive, DriveOversampling::TwoX, RenderQuality::Offline)
    }

    pub(crate) fn with_quality(
        drive: &Drive,
        drive_oversampling: DriveOversampling,
        render_quality: RenderQuality,
    ) -> Self {
        let mode = match (render_quality, drive_oversampling) {
            (RenderQuality::Offline, _) => DriveMode::Offline8x,
            (RenderQuality::Live, DriveOversampling::TwoX) => DriveMode::Live2x,
            (RenderQuality::Live, DriveOversampling::Off) => DriveMode::LiveOff,
        };
        let amount = f64::from(drive.amount);
        let gain = db_to_gain(amount);
        let focus = f64::from(drive.focus);
        Self {
            mode,
            gain,
            inverse: 1.0 / gain,
            character: f64::from(drive.character) / 100.0,
            mix: f64::from(drive.mix) / 100.0,
            output: db_to_gain(f64::from(drive.output)),
            focus: FOCUS_Q.map(|q| Coefficients::high_pass(focus, q)),
            blocker: pole(1.0 / (std::f64::consts::TAU * BLOCKER_HZ)),
            poles: [pole(MATCH_TIME), pole(LEVEL_TIME)],
            copy: [
                db_to_gain(-MATCH_BELOW_DB),
                db_to_gain(amount + MATCH_ABOVE_DB),
            ],
            level: [db_to_gain(-OUTPUT_MATCH_DB), db_to_gain(OUTPUT_MATCH_DB)],
        }
    }

    /// Lookahead frames compensated per track (`71` Offline, `0` Live).
    pub(crate) fn latency(&self) -> usize {
        match self.mode {
            DriveMode::Offline8x => LATENCY,
            DriveMode::Live2x | DriveMode::LiveOff => 0,
        }
    }

    #[inline]
    fn gated_ratio(num: f64, den: f64, gate_p: f64, bounds: [f64; 2]) -> f64 {
        let raw = ((num + POWER_FLOOR) / (den + POWER_FLOOR))
            .sqrt()
            .clamp(bounds[0], bounds[1]);
        let gate = gate_p / (gate_p + MATCH_GATE_POWER);
        1.0 + gate * (raw - 1.0)
    }

    #[inline]
    fn matched_gain(
        &self,
        state: &mut State,
        dry_fast_p: f64,
        copy_fast_p: f64,
        update: bool,
    ) -> f64 {
        let matched = if dry_fast_p == 0.0 && copy_fast_p == 0.0 {
            1.0
        } else if update {
            Self::gated_ratio(dry_fast_p, copy_fast_p, dry_fast_p, self.copy)
        } else {
            state.cached_matched
        };
        state.cached_matched = matched;
        matched
    }

    /// The blockers, focus, and gains for the frames of `chunk`, in three
    /// passes: the blockers, the fast and dry detectors, and the copy's gain;
    /// the focus filters; the wet detector and the output level. Each state
    /// takes the same steps in the same order as frame by frame.
    fn finish_stage(
        &self,
        state: &mut State,
        chunk: &mut [[f32; 2]],
        dry: &[[f64; 2]],
        shaped: &[[f64; 2]],
        clean_raw: &[[f64; 2]],
    ) {
        let n = chunk.len();
        let mut change = [[0.0_f64; 2]; STAGE_FRAMES];
        // The fast and the slow dry power, and whether the level updates.
        let mut gates = [([0.0_f64; 2], false); STAGE_FRAMES];
        let (change, gates) = (&mut change[..n], &mut gates[..n]);
        self.stage_differences(state, dry, shaped, clean_raw, change, gates);
        for c in change.iter_mut() {
            *c = state.focus[0].process_unflushed(*c);
        }
        for c in change.iter_mut() {
            *c = state.focus[1].process_unflushed(*c);
        }
        self.apply_stage_mix(state, chunk, dry, change, gates);
    }

    fn stage_differences(
        &self,
        state: &mut State,
        dry: &[[f64; 2]],
        shaped: &[[f64; 2]],
        clean_raw: &[[f64; 2]],
        change: &mut [[f64; 2]],
        gates: &mut [([f64; 2], bool)],
    ) {
        let [fast, slow] = self.poles;
        for (i, (c, gate)) in change.iter_mut().zip(gates.iter_mut()).enumerate() {
            let copy = state.blockers[0].process(shaped[i], self.blocker);
            let clean = state.blockers[1].process(clean_raw[i], self.blocker);
            let dry_power = stereo_power(dry[i]);
            let dry_fast_p = state.detectors[0].follow(dry_power, fast);
            let copy_fast_p = state.detectors[1].follow(stereo_power(copy), fast);
            let dry_slow_p = state.detectors[2].follow(dry_power, slow);
            let update = state.gain_phase == 0;
            let matched = self.matched_gain(state, dry_fast_p, copy_fast_p, update);
            state.gain_phase = if dry_fast_p == 0.0 && dry_slow_p == 0.0 {
                0
            } else {
                (state.gain_phase + 1) & 7
            };
            *c = [matched * copy[0] - clean[0], matched * copy[1] - clean[1]];
            *gate = ([dry_fast_p, dry_slow_p], update);
        }
    }

    fn apply_stage_mix(
        &self,
        state: &mut State,
        chunk: &mut [[f32; 2]],
        dry: &[[f64; 2]],
        change: &[[f64; 2]],
        gates: &[([f64; 2], bool)],
    ) {
        let [_, slow] = self.poles;
        for (i, frame) in chunk.iter_mut().enumerate() {
            let wet = [
                dry[i][0] + self.mix * change[i][0],
                dry[i][1] + self.mix * change[i][1],
            ];
            let wet_slow_p = state.detectors[3].follow(stereo_power(wet), slow);
            let ([dry_fast_p, dry_slow_p], update) = gates[i];
            let level = if dry_fast_p == 0.0 && dry_slow_p == 0.0 {
                self.output
            } else if update {
                Self::gated_ratio(dry_slow_p, wet_slow_p, dry_fast_p, self.level) * self.output
            } else {
                state.cached_level
            };
            state.cached_level = level;
            *frame = [(wet[0] * level) as f32, (wet[1] * level) as f32];
        }
    }

    fn first_sound_offset(frames: &[[f32; 2]], state: &mut State) -> Option<usize> {
        if state.started {
            return Some(0);
        }
        let idx = frames
            .iter()
            .position(|frame| frame.iter().any(|s| s.to_bits() != 0))?;
        state.started = true;
        Some(idx)
    }

    /// Shape the playback samples in `line`, in time order, through the
    /// fast table into `curve`, then pass `line` through its straight-line
    /// reference in place.
    fn shape_live(
        &self,
        adaa: &mut StereoAdaa2,
        reference: &mut StereoLinearAdaa2,
        curve: &mut [[f64; 2]],
        line: &mut [[f64; 2]],
        lut: &[[f64; 4]; LUT_SEGMENTS],
    ) {
        for (c, u) in curve.iter_mut().zip(&*line) {
            *c = [u[0] * self.gain, u[1] * self.gain];
        }
        adaa.run::<true>(curve, self.character, lut);
        for c in curve.iter_mut() {
            *c = [c[0] * self.inverse, c[1] * self.inverse];
        }
        reference.run(line);
    }

    /// The curve and its reference for up to `STAGE_HIGH` samples at eight
    /// times the rate.
    fn shape_high(
        &self,
        high: &[[f32; 2]],
        lanes: &mut [[f32; 4]],
        adaa: &mut StereoAdaa2,
        line: &mut StereoLinearAdaa2,
        lut: &[[f64; 4]; LUT_SEGMENTS],
    ) {
        let (gain, inverse, character) = (self.gain, self.inverse, self.character);
        let mut curve = [[0.0_f64; 2]; STAGE_HIGH];
        let curve = &mut curve[..high.len()];
        for (c, u) in curve.iter_mut().zip(high) {
            *c = [f64::from(u[0]) * gain, f64::from(u[1]) * gain];
        }
        adaa.run::<false>(curve, character, lut);
        for ((lanes, c), u) in lanes.iter_mut().zip(&*curve).zip(high) {
            let clean = line.step([f64::from(u[0]), f64::from(u[1])]);
            *lanes = [
                (c[0] * inverse) as f32,
                (c[1] * inverse) as f32,
                clean[0] as f32,
                clean[1] as f32,
            ];
        }
    }

    /// Shape `chunk` at eight times the rate into `shaped`, its straight-line
    /// reference into `clean_raw`, and delay the clean track into `dry`.
    fn shape_offline(
        &self,
        chunk: &[[f32; 2]],
        offline: &mut Offline8xState,
        adaa: &mut StereoAdaa2,
        line: &mut StereoLinearAdaa2,
        lut: &[[f64; 4]; LUT_SEGMENTS],
        [dry, shaped, clean_raw]: [&mut [[f64; 2]]; 3],
    ) {
        let silent = chunk.iter().flatten().all(|sample| sample.to_bits() == 0);
        if silent && offline.silence >= MEMORY {
            // Every filter holds only silence, so each frame repeats the last.
            dry.fill([0.0; 2]);
            shaped.fill(offline.rest[0]);
            clean_raw.fill(offline.rest[1]);
            return;
        }
        offline.silence = if silent {
            offline.silence + chunk.len()
        } else {
            0
        };
        let mut high = [[0.0_f32; 2]; BATCH_8X];
        let high = &mut high[..8 * chunk.len()];
        offline.up.run(chunk, high);
        // The curve's left and right, then the reference's.
        let mut lanes = [[0.0_f32; 4]; BATCH_8X];
        let lanes = &mut lanes[..high.len()];
        for (lanes, high) in lanes.chunks_mut(STAGE_HIGH).zip(high.chunks(STAGE_HIGH)) {
            self.shape_high(high, lanes, adaa, line, lut);
        }
        let mut low = [[0.0_f32; 4]; BATCH];
        let low = &mut low[..chunk.len()];
        offline.down.run(lanes, low);
        for (i, (low, frame)) in low.iter().zip(chunk).enumerate() {
            let [left, right, clean_left, clean_right] = low.map(f64::from);
            shaped[i] = [left, right];
            clean_raw[i] = [clean_left, clean_right];
            for ch in 0..2 {
                dry[i][ch] = f64::from(offline.dry[ch].push(frame[ch]));
            }
        }
        if let (Some(shaped), Some(clean)) = (shaped.last(), clean_raw.last()) {
            offline.rest = [*shaped, *clean];
        }
    }

    /// Drive up to `STAGE_FRAMES` frames, one stage at a time: the path to
    /// the curve and its reference for every frame, then the blockers, focus,
    /// and gains for every frame. Each stage repeats only its own short chain
    /// of dependent steps, so the processor overlaps the frames, which one
    /// long chain per frame stops. Each state takes the same steps in the
    /// same order as frame by frame, so the result does not change.
    fn process_stage_chunk(
        &self,
        chunk: &mut [[f32; 2]],
        state: &mut State,
        lut: &[[f64; 4]; LUT_SEGMENTS],
    ) {
        let n = chunk.len();
        let mut dry = [[0.0_f64; 2]; STAGE_FRAMES];
        let mut shaped = [[0.0_f64; 2]; STAGE_FRAMES];
        let mut clean_raw = [[0.0_f64; 2]; STAGE_FRAMES];
        let (dry, shaped, clean_raw) = (&mut dry[..n], &mut shaped[..n], &mut clean_raw[..n]);
        for (d, frame) in dry.iter_mut().zip(&*chunk) {
            *d = [f64::from(frame[0]), f64::from(frame[1])];
        }
        match &mut state.path {
            PathState::Offline8x(offline) => {
                self.shape_offline(
                    chunk,
                    offline,
                    &mut state.adaa,
                    &mut state.line,
                    lut,
                    [&mut *dry, &mut *shaped, &mut *clean_raw],
                );
            }
            PathState::Live2x {
                up,
                curve_down,
                line_down,
            } => {
                let mut curve = [[0.0_f64; 2]; STAGE_HIGH];
                let mut line = [[0.0_f64; 2]; STAGE_HIGH];
                let (curve, line) = (&mut curve[..2 * n], &mut line[..2 * n]);
                for (pair, d) in line.as_chunks_mut::<2>().0.iter_mut().zip(&*dry) {
                    *pair = up.step(*d);
                }
                self.shape_live(&mut state.adaa, &mut state.line, curve, line, lut);
                let pairs = curve.as_chunks::<2>().0.iter().zip(line.as_chunks::<2>().0);
                for (i, (c, l)) in pairs.enumerate() {
                    shaped[i] = curve_down.step(*c);
                    clean_raw[i] = line_down.step(*l);
                }
            }
            PathState::LiveOff => {
                clean_raw.copy_from_slice(dry);
                self.shape_live(&mut state.adaa, &mut state.line, shaped, clean_raw, lut);
            }
        }
        self.finish_stage(state, chunk, dry, shaped, clean_raw);
    }

    fn flush_end_of_block(state: &mut State) {
        state.focus[0].flush_state();
        state.focus[1].flush_state();
        if let PathState::Live2x {
            up,
            curve_down,
            line_down,
        } = &mut state.path
        {
            up.flush_state();
            curve_down.flush_state();
            line_down.flush_state();
        }
    }

    /// Drive interleaved stereo frames in place. Offline output follows its
    /// input by `LATENCY` (`71`) frames; Live has `0` lookahead.
    pub(crate) fn process(&self, frames: &mut [f32], state: &mut State) {
        let lut = &*F2_TANH_LUT;
        let frames_slice = frames.as_chunks_mut::<2>().0;
        let Some(first_sound) = Self::first_sound_offset(frames_slice, state) else {
            return;
        };
        for chunk in frames_slice[first_sound..].chunks_mut(STAGE_FRAMES) {
            self.process_stage_chunk(chunk, state, lut);
        }
        Self::flush_end_of_block(state);
    }
}

/// The most frames that `Run::process_stage_chunk` takes at once.
const STAGE_FRAMES: usize = BATCH;
/// The most samples per channel of one stage at the 2x rate.
pub(super) const STAGE_HIGH: usize = 2 * STAGE_FRAMES;

#[derive(Clone, Copy)]
struct Offline8xState {
    /// The curve and its reference hear the same samples.
    up: BatchUp8x<2>,
    /// The curve's left and right, then the reference's.
    down: BatchDown8x<4>,
    dry: [Delay<LATENCY>; 2],
    /// The frames of silence since the last sound, counted up to `MEMORY`.
    silence: usize,
    /// The last frame of the curve and of the reference.
    rest: [[f64; 2]; 2],
}

impl Offline8xState {
    const ZERO: Self = Self {
        up: BatchUp8x::ZERO,
        down: BatchDown8x::ZERO,
        dry: [Delay::ZERO; 2],
        silence: 0,
        rest: [[0.0; 2]; 2],
    };
}

#[derive(Clone)]
#[expect(
    clippy::large_enum_variant,
    reason = "audio-thread live 2x path avoids heap allocation"
)]
enum PathState {
    Offline8x(Box<Offline8xState>),
    /// One upsampler feeds the curve and the reference; each has its own
    /// downsampler.
    Live2x {
        up: StereoUpsampler2x,
        curve_down: StereoDownsampler2x,
        line_down: StereoDownsampler2x,
    },
    LiveOff,
}

impl PathState {
    const LIVE_2X: Self = Self::Live2x {
        up: StereoUpsampler2x::ZERO,
        curve_down: StereoDownsampler2x::ZERO,
        line_down: StereoDownsampler2x::ZERO,
    };

    fn for_mode(mode: DriveMode) -> Self {
        match mode {
            DriveMode::Offline8x => Self::Offline8x(Box::new(Offline8xState::ZERO)),
            DriveMode::Live2x => Self::LIVE_2X,
            DriveMode::LiveOff => Self::LiveOff,
        }
    }

    fn reset(&mut self, mode: DriveMode) {
        match (self, mode) {
            (Self::Offline8x(offline), DriveMode::Offline8x) => **offline = Offline8xState::ZERO,
            (slot @ Self::Live2x { .. }, DriveMode::Live2x) => *slot = Self::LIVE_2X,
            (Self::LiveOff, DriveMode::LiveOff) => {}
            (slot, target) => *slot = Self::for_mode(target),
        }
    }
}

/// The drive's history: oversamplers, ADAA2 integrators, blockers, focus
/// filter, and power detectors. Allocated once before playback starts.
#[derive(Clone)]
pub(crate) struct State {
    pub(super) started: bool,
    path: PathState,
    adaa: StereoAdaa2,
    line: StereoLinearAdaa2,
    /// The blockers of the copy and of the reference.
    blockers: [StereoDcBlocker; 2],
    focus: [StereoBiquad; 2],
    detectors: [PowerDetector; 4],
    gain_phase: u8,
    cached_matched: f64,
    cached_level: f64,
    /// The input frame that the next block starts with, when the history
    /// leads up to it.
    pub(crate) next: Option<u64>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            started: false,
            path: PathState::LiveOff,
            adaa: StereoAdaa2::default(),
            line: StereoLinearAdaa2::default(),
            blockers: [StereoDcBlocker::ZERO; 2],
            focus: [StereoBiquad::FLAT; 2],
            detectors: [PowerDetector::default(); 4],
            gain_phase: 0,
            cached_matched: 1.0,
            cached_level: 1.0,
            next: None,
        }
    }
}

impl State {
    /// A history of silence for `run`.
    pub(crate) fn new(run: &Run) -> Self {
        Self {
            path: PathState::for_mode(run.mode),
            focus: run.focus.map(StereoBiquad::new),
            cached_level: run.output,
            ..Self::default()
        }
    }

    /// Clear all internal history in place for a seek, without heap allocations.
    pub(crate) fn reset(&mut self, run: &Run) {
        self.started = false;
        self.path.reset(run.mode);
        self.adaa = StereoAdaa2::default();
        self.line = StereoLinearAdaa2::default();
        self.blockers = [StereoDcBlocker::ZERO; 2];
        self.focus = run.focus.map(StereoBiquad::new);
        self.detectors = [PowerDetector::default(); 4];
        self.gain_phase = 0;
        self.cached_matched = 1.0;
        self.cached_level = run.output;
        self.next = None;
    }
}

#[inline]
fn stereo_power(pair: [f64; 2]) -> f64 {
    0.5 * (pair[0] * pair[0] + pair[1] * pair[1])
}
