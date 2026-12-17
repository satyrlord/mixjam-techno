//! The board: the state of every pedal, and one frame's way through the
//! pedals that are on, in the board's order.
use super::booster::{self, clamp16};
use super::{MasterChain, PedalKind, dsp, pedals};
use crate::fx::RenderQuality;
use crate::playback_quality::Oversampling;

/// Playback keeps this delay even as pedals switch, so the timeline and
/// both sides of a crossfade stay aligned. Export uses only active delays.
pub(super) const LIVE_LATENCY: usize =
    4 * pedals::LIVE_SAT_LATENCY + pedals::Multiband::LATENCY + pedals::Limiter::LATENCY;

/// A stereo frame between two pedals.
#[derive(Clone, Copy)]
enum Frame {
    /// Normalized floats, as the mix and the mastering pedals use.
    Audio(f32, f32),
    /// 16-bit samples, as the Booster pedals take them.
    Integers(i32, i32),
    /// 16-bit samples as floats, as the Booster equaliser gives them.
    Floats(f32, f32),
}
impl Frame {
    /// Leaving the Booster pedals, samples are clamped to 16 bits, as at the
    /// end of the original's stereo path.
    fn audio(self) -> (f32, f32) {
        match self {
            Self::Audio(left, right) => (left, right),
            _ => {
                let (left, right) = self.integers();
                (
                    f32::from(clamp16(left)) / 32768.0,
                    f32::from(clamp16(right)) / 32768.0,
                )
            }
        }
    }
    /// An integer becomes a float exactly; a float becomes an integer by
    /// truncation, and a normalized float by rounding to 16 bits.
    fn integers(self) -> (i32, i32) {
        match self {
            Self::Audio(left, right) => (
                i32::from(crate::audio::float_to_i16(left)),
                i32::from(crate::audio::float_to_i16(right)),
            ),
            Self::Integers(left, right) => (left, right),
            Self::Floats(left, right) => (left as i32, right as i32),
        }
    }
    fn floats(self) -> (f32, f32) {
        match self {
            Self::Floats(left, right) => (left, right),
            _ => {
                let (left, right) = self.integers();
                (left as f32, right as f32)
            }
        }
    }
}

/// A block of delayed keys for the four keyed pedals.
pub(super) type KeyBlock = [Option<[(f32, f32); 256]>; 4];

#[derive(Clone, Copy, PartialEq, Eq)]
enum BlockKind {
    Audio,
    Floats,
    Integers,
}

struct BlockBuf {
    kind: BlockKind,
    len: usize,
    floats: [[f32; 2]; 256],
    ints: [[i32; 2]; 256],
}

impl BlockBuf {
    fn new(len: usize) -> Self {
        Self {
            kind: BlockKind::Audio,
            len,
            floats: [[0.0; 2]; 256],
            ints: [[0; 2]; 256],
        }
    }

    fn ensure_audio(&mut self, chunk: &mut [[f32; 2]]) {
        match self.kind {
            BlockKind::Audio => return,
            BlockKind::Floats => {
                for (dst, &[l, r]) in chunk.iter_mut().zip(&self.floats[..self.len]) {
                    *dst = [
                        f32::from(clamp16(l as i32)) / 32768.0,
                        f32::from(clamp16(r as i32)) / 32768.0,
                    ];
                }
            }
            BlockKind::Integers => {
                for (dst, &[l, r]) in chunk.iter_mut().zip(&self.ints[..self.len]) {
                    *dst = [
                        f32::from(clamp16(l)) / 32768.0,
                        f32::from(clamp16(r)) / 32768.0,
                    ];
                }
            }
        }
        self.kind = BlockKind::Audio;
    }

    fn ensure_floats(&mut self, chunk: &[[f32; 2]]) {
        match self.kind {
            BlockKind::Floats => return,
            BlockKind::Audio => {
                for (dst, &[l, r]) in self.floats[..self.len].iter_mut().zip(chunk) {
                    *dst = [
                        f32::from(crate::audio::float_to_i16(l)),
                        f32::from(crate::audio::float_to_i16(r)),
                    ];
                }
            }
            BlockKind::Integers => {
                for (dst, &[l, r]) in self.floats[..self.len]
                    .iter_mut()
                    .zip(&self.ints[..self.len])
                {
                    *dst = [l as f32, r as f32];
                }
            }
        }
        self.kind = BlockKind::Floats;
    }

    fn ensure_integers(&mut self, chunk: &[[f32; 2]]) {
        match self.kind {
            BlockKind::Integers => return,
            BlockKind::Audio => {
                for (dst, &[l, r]) in self.ints[..self.len].iter_mut().zip(chunk) {
                    *dst = [
                        i32::from(crate::audio::float_to_i16(l)),
                        i32::from(crate::audio::float_to_i16(r)),
                    ];
                }
            }
            BlockKind::Floats => {
                for (dst, &[l, r]) in self.ints[..self.len]
                    .iter_mut()
                    .zip(&self.floats[..self.len])
                {
                    *dst = [l as i32, r as i32];
                }
            }
        }
        self.kind = BlockKind::Integers;
    }
}

/// The state of every pedal and the settings it runs with.
#[derive(Clone, Copy)]
pub(super) struct Board {
    pub(super) chain: MasterChain,
    pub(super) live: bool,
    render_quality: RenderQuality,
    latency: usize,
    pub(super) padding: [dsp::Delay<LIVE_LATENCY>; 2],
    pub(super) equalizer: booster::Equalizer,
    pub(super) compressor: booster::Compressor,
    pub(super) wide: booster::Wide,
    soft_clip: pedals::SoftClip,
    tube: pedals::Tube,
    trim_eq: pedals::TrimEq,
    pub(super) bus_compressor: pedals::BusCompressor,
    maximizer: pedals::Maximizer,
    lift_eq: pedals::LiftEq,
    tape: pedals::Tape,
    imaging: pedals::Imaging,
    pub(super) multiband: pedals::Multiband,
    pub(super) limiter: pedals::Limiter,
    /// Each keyed pedal's key, in `PedalKind::KEYED` order, delayed by the
    /// pedals that run before it, so that it lines up with the sound.
    key_delays: [[dsp::Delay<LIVE_LATENCY>; 2]; 4],
    key_lags: [usize; 4],
    /// Remaining frames until an idle key delay ring holds all zeroes.
    key_active_frames: [usize; 4],
}
/// A frame of each keyed pedal's key, in `PedalKind::KEYED` order: `None`
/// for a pedal that listens to its own input.
pub(super) type KeyFrame = [Option<(f32, f32)>; 4];
impl Board {
    #[cfg(test)]
    pub(super) fn new() -> Self {
        Self::build(RenderQuality::Offline, Oversampling::FourX)
    }

    pub(super) fn offline() -> Box<Self> {
        Box::new(Self::build(RenderQuality::Offline, Oversampling::FourX))
    }

    pub(super) fn with_quality(quality: Oversampling) -> Box<Self> {
        Box::new(Self::build(RenderQuality::Live, quality))
    }

    #[expect(
        clippy::large_stack_arrays,
        reason = "embedded key delays keep Board Copy for audio-thread rewiring"
    )]
    fn build(render_quality: RenderQuality, live_os: Oversampling) -> Self {
        Self {
            chain: MasterChain::default(),
            live: false,
            render_quality,
            latency: 0,
            padding: [dsp::Delay::ZERO; 2],
            key_delays: [[dsp::Delay::ZERO; 2]; 4],
            key_lags: [0; 4],
            key_active_frames: [0; 4],
            equalizer: booster::Equalizer::new(),
            compressor: booster::Compressor::at_load(),
            wide: booster::Wide::new(),
            soft_clip: pedals::SoftClip::with_render_quality(render_quality, live_os),
            tube: pedals::Tube::with_render_quality(render_quality, live_os),
            trim_eq: pedals::TrimEq::new(),
            bus_compressor: pedals::BusCompressor::new(),
            maximizer: pedals::Maximizer::with_render_quality(render_quality, live_os),
            lift_eq: pedals::LiftEq::new(),
            tape: pedals::Tape::with_render_quality(render_quality, live_os),
            imaging: pedals::Imaging::new(),
            multiband: pedals::Multiband::new(),
            limiter: pedals::Limiter::new(),
        }
    }
    /// Take new settings. A pedal that switches on starts from a clear
    /// state, as the original's enable calls do; other changes keep the
    /// state, and the mastering pedals glide to their new settings.
    pub(super) fn apply(&mut self, chain: &MasterChain) {
        let old = self.chain;
        let switched_on = |kind| chain.runs(kind) && !old.runs(kind);
        self.apply_boosters(chain, switched_on);
        self.apply_mastering(chain);
        // Leaving bypass switches on every pedal that is on.
        for kind in PedalKind::ALL.into_iter().filter(|kind| switched_on(*kind)) {
            self.clear(kind);
        }
        self.chain = *chain;
        self.update_timing();
    }

    fn apply_boosters(&mut self, chain: &MasterChain, switched_on: impl Fn(PedalKind) -> bool) {
        if switched_on(PedalKind::BoosterEq) {
            self.equalizer.clear();
        }
        if chain.booster_eq.bands != self.chain.booster_eq.bands {
            self.equalizer.set(&chain.booster_eq.bands);
        }
        if switched_on(PedalKind::BoosterCompressor) {
            self.compressor.clear();
        }
        let compressor = &chain.booster_compressor;
        self.compressor
            .set(compressor.drive, compressor.speed, compressor.gain);
        if switched_on(PedalKind::BoosterWide) {
            self.wide.clear();
        }
        self.wide.set(chain.booster_wide.spread);
    }

    fn apply_mastering(&mut self, chain: &MasterChain) {
        self.soft_clip.set(&chain.soft_clip);
        self.tube.set(&chain.tube);
        self.trim_eq.set(&chain.trim_eq);
        self.bus_compressor.set(&chain.bus_compressor);
        self.maximizer.set(&chain.maximizer);
        self.lift_eq.set(&chain.lift_eq);
        self.tape.set(&chain.tape);
        self.imaging.set(&chain.imaging);
        self.multiband.set(&chain.multiband);
        self.limiter.set(&chain.limiter);
    }

    fn update_timing(&mut self) {
        self.key_lags = [0; 4];
        let mut lag = 0;
        for kind in self
            .chain
            .order
            .into_iter()
            .filter(|kind| self.chain.runs(*kind))
        {
            if let Some(index) = PedalKind::KEYED.iter().position(|keyed| *keyed == kind) {
                self.key_lags[index] = lag;
            }
            lag += kind.latency_for(self.render_quality);
        }
        self.latency = lag;
    }

    pub(super) fn latency(&self) -> usize {
        if self.live {
            LIVE_LATENCY
        } else {
            self.latency
        }
    }
    /// Where each keyed pedal finds its key among `keys`: `None` for its
    /// own input or a pedal that does not run, `Some(None)` for silence.
    pub(super) fn key_slots(&self, keys: &crate::ducker::Keys) -> [Option<Option<usize>>; 4] {
        PedalKind::KEYED.map(|kind| {
            self.chain
                .runs(kind)
                .then(|| keys.slot(self.chain.key(kind)))
                .flatten()
        })
    }
    /// Clear a mastering pedal's state and move it straight to its settings.
    fn clear(&mut self, kind: PedalKind) {
        match kind {
            PedalKind::SoftClip => self.soft_clip.clear(),
            PedalKind::Tube => self.tube.clear(),
            PedalKind::TrimEq => self.trim_eq.clear(),
            PedalKind::BusCompressor => self.bus_compressor.clear(),
            PedalKind::Maximizer => self.maximizer.clear(),
            PedalKind::LiftEq => self.lift_eq.clear(),
            PedalKind::Tape => self.tape.clear(),
            PedalKind::Imaging => self.imaging.clear(),
            PedalKind::Multiband => self.multiband.clear(),
            PedalKind::Limiter => self.limiter.clear(),
            PedalKind::BoosterEq | PedalKind::BoosterCompressor | PedalKind::BoosterWide => {}
        }
    }
    /// Begin as a board that has run with its settings for a while.
    pub(super) fn settle(&mut self) {
        self.compressor.settle();
        self.key_active_frames = [0; 4];
        for kind in PedalKind::ALL {
            self.clear(kind);
        }
    }
    /// Whether new settings switch or move a pedal, or bypass the board.
    pub(super) fn rewired(&self, chain: &MasterChain) -> bool {
        chain.bypass != self.chain.bypass
            || chain.order != self.chain.order
            || PedalKind::ALL
                .into_iter()
                .any(|kind| chain.is_on(kind) != self.chain.is_on(kind))
    }
    #[inline]
    pub(super) fn process(&mut self, left: f32, right: f32, keys: KeyFrame) -> (f32, f32) {
        let mut delayed = [None; 4];
        for (index, key) in keys.into_iter().enumerate() {
            let lag = self.key_lags[index];
            let [delay_left, delay_right] = &mut self.key_delays[index];
            if let Some((key_left, key_right)) = key {
                self.key_active_frames[index] = LIVE_LATENCY;
                delayed[index] = Some((
                    delay_left.push_delayed(key_left, lag),
                    delay_right.push_delayed(key_right, lag),
                ));
            } else if self.key_active_frames[index] > 0 {
                self.key_active_frames[index] -= 1;
                delay_left.push_delayed(0.0, lag);
                delay_right.push_delayed(0.0, lag);
            }
        }
        let (left, right) = self
            .run(Frame::Audio(left, right), delayed, self.chain.order)
            .audio();
        if self.live {
            let padding = LIVE_LATENCY - self.latency;
            (
                self.padding[0].push_delayed(left, padding),
                self.padding[1].push_delayed(right, padding),
            )
        } else {
            (left, right)
        }
    }

    fn prepare_key_block(
        &mut self,
        len: usize,
        keys: &crate::ducker::Keys,
        slots: [Option<Option<usize>>; 4],
        offset: usize,
        gains: Option<&[f32]>,
    ) -> KeyBlock {
        let mut delayed = [None; 4];
        for (index, slot) in slots.into_iter().enumerate() {
            let lag = self.key_lags[index];
            let [delay_left, delay_right] = &mut self.key_delays[index];
            if let Some(slot) = slot {
                self.key_active_frames[index] = LIVE_LATENCY;
                let mut buf = [(0.0_f32, 0.0_f32); 256];
                for (i, dst) in buf[..len].iter_mut().enumerate() {
                    let (kl, kr) = keys.frame(slot, offset + i);
                    let g = gains.map_or(1.0, |g| g[i]);
                    *dst = (
                        delay_left.push_delayed(kl * g, lag),
                        delay_right.push_delayed(kr * g, lag),
                    );
                }
                delayed[index] = Some(buf);
            } else if self.key_active_frames[index] > 0 {
                let drain = self.key_active_frames[index].min(len);
                self.key_active_frames[index] -= drain;
                for _ in 0..drain {
                    delay_left.push_delayed(0.0, lag);
                    delay_right.push_delayed(0.0, lag);
                }
            }
        }
        delayed
    }

    pub(super) fn process_block(
        &mut self,
        chunk: &mut [[f32; 2]],
        keys: &crate::ducker::Keys,
        slots: [Option<Option<usize>>; 4],
        offset: usize,
        gains: Option<&[f32]>,
    ) {
        debug_assert!(chunk.len() <= 256);
        let len = chunk.len();
        let delayed = self.prepare_key_block(len, keys, slots, offset, gains);
        self.run_block(chunk, &delayed);
        if self.live {
            let padding = LIVE_LATENCY - self.latency;
            for [left, right] in chunk.iter_mut() {
                *left = self.padding[0].push_delayed(*left, padding);
                *right = self.padding[1].push_delayed(*right, padding);
            }
        }
    }

    fn run_block(&mut self, chunk: &mut [[f32; 2]], keys: &KeyBlock) {
        let phases = dsp::TruePeak::phases();
        let mut buf = BlockBuf::new(chunk.len());
        let booster_key = keys[0].as_ref().map(|buf| &buf[..chunk.len()]);
        for kind in self.chain.order {
            if !self.chain.runs(kind) {
                continue;
            }
            if self.run_booster_block(kind, &mut buf, chunk, booster_key) {
                continue;
            }
            buf.ensure_audio(chunk);
            if kind == PedalKind::Tape {
                for [l, r] in chunk.iter_mut() {
                    (*l, *r) = self.tape.process(*l, *r);
                }
                continue;
            }
            if !self.run_master_sat_block(kind, chunk, phases)
                && !self.run_master_filter_block(kind, chunk)
            {
                self.run_master_dynamics_block(kind, chunk, keys);
            }
        }
        buf.ensure_audio(chunk);
    }

    fn run_booster_block(
        &mut self,
        kind: PedalKind,
        buf: &mut BlockBuf,
        chunk: &[[f32; 2]],
        booster_key: Option<&[(f32, f32)]>,
    ) -> bool {
        match kind {
            PedalKind::BoosterEq => {
                buf.ensure_floats(chunk);
                for [l, r] in &mut buf.floats[..buf.len] {
                    *l = self.equalizer.process(0, *l);
                    *r = self.equalizer.process(1, *r);
                }
                true
            }
            PedalKind::BoosterCompressor => {
                buf.ensure_integers(chunk);
                for (i, [l, r]) in buf.ints[..buf.len].iter_mut().enumerate() {
                    let key = booster_key.map(|k| {
                        (
                            i32::from(crate::audio::float_to_i16(k[i].0)),
                            i32::from(crate::audio::float_to_i16(k[i].1)),
                        )
                    });
                    (*l, *r) = self.compressor.process_keyed(*l, *r, key);
                }
                true
            }
            PedalKind::BoosterWide => {
                buf.ensure_integers(chunk);
                for [l, r] in &mut buf.ints[..buf.len] {
                    (*l, *r) = self.wide.process(*l, *r);
                }
                true
            }
            _ => false,
        }
    }

    fn run_master_sat_block(
        &mut self,
        kind: PedalKind,
        chunk: &mut [[f32; 2]],
        phases: &[[f32; 4]; 32],
    ) -> bool {
        match kind {
            PedalKind::SoftClip => {
                for [l, r] in chunk {
                    (*l, *r) = self.soft_clip.process(*l, *r);
                }
                true
            }
            PedalKind::Tube => {
                for [l, r] in chunk {
                    (*l, *r) = self.tube.process(*l, *r);
                }
                true
            }
            PedalKind::Maximizer => {
                for [l, r] in chunk {
                    (*l, *r) = self.maximizer.process_with_phases(*l, *r, phases);
                }
                true
            }
            _ => false,
        }
    }

    fn run_master_filter_block(&mut self, kind: PedalKind, chunk: &mut [[f32; 2]]) -> bool {
        match kind {
            PedalKind::TrimEq => {
                for [l, r] in chunk {
                    (*l, *r) = self.trim_eq.process(*l, *r);
                }
                true
            }
            PedalKind::LiftEq => {
                for [l, r] in chunk {
                    (*l, *r) = self.lift_eq.process(*l, *r);
                }
                true
            }
            PedalKind::Imaging => {
                for [l, r] in chunk {
                    (*l, *r) = self.imaging.process(*l, *r);
                }
                true
            }
            _ => false,
        }
    }

    fn run_master_dynamics_block(
        &mut self,
        kind: PedalKind,
        chunk: &mut [[f32; 2]],
        keys: &KeyBlock,
    ) {
        let phases = dsp::TruePeak::phases();
        let key_at = |slot: usize, i: usize| keys[slot].as_ref().map(|buf| buf[i]);
        match kind {
            PedalKind::BusCompressor => {
                for (i, [l, r]) in chunk.iter_mut().enumerate() {
                    (*l, *r) = self.bus_compressor.process_keyed(*l, *r, key_at(1, i));
                }
            }
            PedalKind::Multiband => {
                for (i, [l, r]) in chunk.iter_mut().enumerate() {
                    (*l, *r) = self.multiband.process_keyed(*l, *r, key_at(2, i));
                }
            }
            _ => {
                for (i, [l, r]) in chunk.iter_mut().enumerate() {
                    (*l, *r) = self
                        .limiter
                        .process_keyed_with_phases(*l, *r, key_at(3, i), phases);
                }
            }
        }
    }
    /// One frame through the pedals that are on, in order. As in the original
    /// library, the Booster equaliser works on floats and the other
    /// Booster pedals on integers; the samples change kind only where two
    /// neighbouring pedals differ. In the original's order the Booster pedals
    /// are the library's stereo path.
    /// `keys` holds each keyed pedal's key, already lined up with the frame.
    fn run(
        &mut self,
        mut frame: Frame,
        keys: KeyFrame,
        order: impl IntoIterator<Item = PedalKind>,
    ) -> Frame {
        let [booster_key, compressor_key, multiband_key, limiter_key] = keys;
        for kind in order {
            if !self.chain.runs(kind) {
                continue;
            }
            frame = match kind {
                PedalKind::BoosterEq => {
                    let (left, right) = frame.floats();
                    Frame::Floats(
                        self.equalizer.process(0, left),
                        self.equalizer.process(1, right),
                    )
                }
                PedalKind::BoosterCompressor => {
                    let (left, right) = frame.integers();
                    let key = booster_key.map(|(key_left, key_right)| {
                        (
                            i32::from(crate::audio::float_to_i16(key_left)),
                            i32::from(crate::audio::float_to_i16(key_right)),
                        )
                    });
                    let (left, right) = self.compressor.process_keyed(left, right, key);
                    Frame::Integers(left, right)
                }
                PedalKind::BoosterWide => {
                    let (left, right) = frame.integers();
                    let (left, right) = self.wide.process(left, right);
                    Frame::Integers(left, right)
                }
                _ => self.run_master_frame(
                    kind,
                    frame.audio(),
                    [compressor_key, multiband_key, limiter_key],
                ),
            };
        }
        frame
    }

    fn run_master_frame(
        &mut self,
        kind: PedalKind,
        (left, right): (f32, f32),
        [compressor, multiband, limiter]: [Option<(f32, f32)>; 3],
    ) -> Frame {
        let (l, r) = match kind {
            PedalKind::BusCompressor => self.bus_compressor.process_keyed(left, right, compressor),
            PedalKind::Multiband => self.multiband.process_keyed(left, right, multiband),
            PedalKind::Limiter => self.limiter.process_keyed(left, right, limiter),
            _ => self.run_unkeyed_frame(kind, left, right),
        };
        Frame::Audio(l, r)
    }

    fn run_unkeyed_frame(&mut self, kind: PedalKind, left: f32, right: f32) -> (f32, f32) {
        match kind {
            PedalKind::SoftClip => self.soft_clip.process(left, right),
            PedalKind::Tube => self.tube.process(left, right),
            PedalKind::TrimEq => self.trim_eq.process(left, right),
            PedalKind::Maximizer => self.maximizer.process(left, right),
            PedalKind::LiftEq => self.lift_eq.process(left, right),
            PedalKind::Tape => self.tape.process(left, right),
            PedalKind::Imaging => self.imaging.process(left, right),
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
impl Board {
    pub(super) fn settled(chain: &MasterChain) -> Self {
        let mut board = Self::new();
        board.apply(chain);
        board.settle();
        board
    }
    /// Compare only the original Booster path, before the output limiter.
    pub(super) fn process_integers(&mut self, left: i32, right: i32) -> (i16, i16) {
        let order = self
            .chain
            .order
            .into_iter()
            .filter(|kind| kind.is_booster());
        let (left, right) = self
            .run(Frame::Integers(left, right), [None; 4], order)
            .integers();
        (clamp16(left), clamp16(right))
    }
}
