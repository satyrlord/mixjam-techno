//! The processor: runs the board over blocks of stereo audio, takes new
//! settings, crossfades between boards, and feeds the meters.
use super::board::{Board, KeyFrame, LIVE_LATENCY};
use super::dsp::{self, Smoothed};
use super::{
    MasterChain, MasterControl, PedalKind,
    meters::{self, PUBLISH_FRAMES},
};
use std::sync::Arc;

/// The crossfade after a pedal is switched or moved during playback: 30 ms.
pub(super) const FADE: usize = 1323;

/// Runs the board over stereo audio. Its state carries from one block to
/// the next.
pub struct MasterProcessor {
    control: Option<(Arc<MasterControl>, u64)>,
    trim: Smoothed,
    pub(super) board: Box<Board>,
    /// The board before the last switch or move, while it fades out.
    previous: Box<Board>,
    /// Frames left of the crossfade from `previous` to `board`.
    fade: usize,
    /// Let a rewired board fill its delays before it joins the crossfade.
    warmup: usize,
    meters: Option<Box<meters::Meters>>,
    /// Do not measure the padding that playback removes before its first frame.
    meter_lead: usize,
    /// Frames measured since the meters last published.
    unpublished: usize,
}
impl MasterProcessor {
    /// Construct the offline export processor at 8x FIR + ADAA2 quality.
    pub fn new(chain: &MasterChain) -> Self {
        Self::from_board(chain, Board::offline())
    }

    /// Construct live playback saturation at an explicit oversampling quality.
    pub fn with_quality(
        chain: &MasterChain,
        quality: crate::playback_quality::Oversampling,
    ) -> Self {
        Self::from_board(chain, Board::with_quality(quality))
    }

    fn from_board(chain: &MasterChain, board: Board) -> Self {
        dsp::prepare_tables();
        let mut board = Box::new(board);
        board.apply(chain);
        board.settle();
        Self {
            control: None,
            trim: Smoothed::new(chain.trim_gain()),
            previous: board.clone(),
            board,
            fade: 0,
            warmup: 0,
            meters: None,
            meter_lead: 0,
            unpublished: 0,
        }
    }
    /// A processor that takes its settings from `control` as they change
    /// and measures for its meters.
    pub fn live(control: Arc<MasterControl>) -> Self {
        Self::live_with_quality(control, crate::playback_quality::Oversampling::FourX)
    }

    pub fn live_with_quality(
        control: Arc<MasterControl>,
        quality: crate::playback_quality::Oversampling,
    ) -> Self {
        let mut seen = 0;
        let chain = control.poll(&mut seen).unwrap_or_else(|| control.get());
        let mut processor = Self::with_quality(&chain, quality);
        processor.board.live = true;
        processor.previous.live = true;
        processor.meters = Some(Box::new(meters::Meters::new(&control.meters)));
        processor.meter_lead = LIVE_LATENCY;
        processor.control = Some((control, seen));
        processor
    }
    /// The frames by which the output follows the input.
    pub fn latency(&self) -> usize {
        self.board.latency()
    }
    fn update(&mut self, chain: &MasterChain) {
        self.trim.set(chain.trim_gain());
        if self.board.rewired(chain) {
            *self.previous = *self.board;
            self.board.padding = [dsp::Delay::ZERO; 2];
            self.fade = FADE;
            self.warmup = LIVE_LATENCY;
        }
        self.board.apply(chain);
    }
    /// Process interleaved stereo samples in place: the trim, then the hold
    /// to full scale, then the pedals. The trim comes first, so a lower trim
    /// keeps a hot mix from clipping.
    pub fn process(&mut self, block: &mut [f32]) {
        self.process_keyed(block, crate::ducker::Keys::NONE);
    }
    fn poll_if_steady(&mut self) {
        if self.fade == 0
            && let Some((control, seen)) = &mut self.control
            && let Some(chain) = control.poll(seen)
        {
            self.update(&chain);
        }
    }

    /// `process` with the key tracks of the block, which the keyed pedals
    /// listen to after the same trim.
    pub fn process_keyed(&mut self, block: &mut [f32], keys: crate::ducker::Keys) {
        self.poll_if_steady();
        let trimmed = !(self.trim.settled() && self.trim.value() == 1.0);
        if !trimmed && !self.board.active && self.fade == 0 && self.meters.is_none() {
            crate::audio::hold_to_full_scale(block);
            return;
        }
        let slots = self.board.key_slots(&keys);
        if self.fade > 0 {
            self.process_crossfade_frames(block, &keys, slots, trimmed);
            return;
        }
        let frames = block.as_chunks_mut::<2>().0;
        let mut offset = 0;
        while offset < frames.len() {
            let step = (frames.len() - offset)
                .min(PUBLISH_FRAMES - self.unpublished)
                .min(256);
            self.process_steady_chunk(
                &mut frames[offset..offset + step],
                &keys,
                slots,
                offset,
                trimmed,
            );
            offset += step;
        }
    }

    fn process_steady_chunk(
        &mut self,
        chunk: &mut [[f32; 2]],
        keys: &crate::ducker::Keys,
        slots: [Option<Option<usize>>; 4],
        offset: usize,
        trimmed: bool,
    ) {
        let mut key_gains = [1.0_f32; 256];
        let gains = self.prepare_chunk_inputs(chunk, trimmed, &mut key_gains);
        if self.board.active || self.board.live {
            self.board.process_block(chunk, keys, slots, offset, gains);
        }
        self.record_chunk_outputs(chunk);
    }

    fn prepare_chunk_inputs<'a>(
        &mut self,
        chunk: &mut [[f32; 2]],
        trimmed: bool,
        key_gains: &'a mut [f32; 256],
    ) -> Option<&'a [f32]> {
        if trimmed {
            for (i, [left, right]) in chunk.iter_mut().enumerate() {
                let gain = self.trim.next() as f32;
                let (l, r) = (*left * gain, *right * gain);
                if let Some(meters) = &mut self.meters {
                    meters.input(l, r);
                }
                *left = l.clamp(-1.0, 1.0);
                *right = r.clamp(-1.0, 1.0);
                key_gains[i] = gain;
            }
            Some(&key_gains[..chunk.len()])
        } else {
            for [left, right] in chunk.iter_mut() {
                if let Some(meters) = &mut self.meters {
                    meters.input(*left, *right);
                }
                *left = left.clamp(-1.0, 1.0);
                *right = right.clamp(-1.0, 1.0);
            }
            None
        }
    }

    fn record_chunk_outputs(&mut self, chunk: &[[f32; 2]]) {
        let len = chunk.len();
        if self.meter_lead >= len {
            self.meter_lead -= len;
        } else {
            let skip = std::mem::take(&mut self.meter_lead);
            if let Some(meters) = &mut self.meters {
                let phases = dsp::TruePeak::phases();
                for &[left, right] in &chunk[skip..] {
                    meters.output_with_phases(left, right, phases);
                }
            }
        }
        self.unpublished += len;
        if self.unpublished == PUBLISH_FRAMES {
            self.publish();
        }
    }

    fn process_crossfade_frames(
        &mut self,
        block: &mut [f32],
        keys: &crate::ducker::Keys,
        slots: [Option<Option<usize>>; 4],
        trimmed: bool,
    ) {
        let key_slots = CrossfadeSlots {
            active: slots,
            previous: self.previous.key_slots(keys),
        };
        for (frame, pair) in block.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            self.process_crossfade_frame(frame, pair, keys, key_slots, trimmed);
        }
    }

    fn process_crossfade_frame(
        &mut self,
        frame: usize,
        pair: &mut [f32; 2],
        keys: &crate::ducker::Keys,
        key_slots: CrossfadeSlots,
        trimmed: bool,
    ) {
        let gain = if trimmed {
            self.trim.next() as f32
        } else {
            1.0
        };
        let (mut l, mut r) = (pair[0] * gain, pair[1] * gain);
        if let Some(meters) = &mut self.meters {
            meters.input(l, r);
        }
        (l, r) = (l.clamp(-1.0, 1.0), r.clamp(-1.0, 1.0));
        let next_keys = build_key_frame(keys, key_slots.active, frame, gain);
        let prev_keys = build_key_frame(keys, key_slots.previous, frame, gain);
        (l, r) = self.apply_frame_board(l, r, next_keys, prev_keys);
        self.record_frame_output(l, r);
        *pair = [l, r];
    }

    fn apply_frame_board(
        &mut self,
        l: f32,
        r: f32,
        next_keys: KeyFrame,
        prev_keys: KeyFrame,
    ) -> (f32, f32) {
        if self.fade > 0 {
            self.crossfade(l, r, next_keys, prev_keys)
        } else if self.board.active || self.board.live {
            self.board.process(l, r, next_keys)
        } else {
            (l, r)
        }
    }

    fn record_frame_output(&mut self, l: f32, r: f32) {
        if self.meter_lead > 0 {
            self.meter_lead -= 1;
        } else if let Some(meters) = &mut self.meters {
            meters.output(l, r);
        }
        self.unpublished += 1;
        if self.unpublished == PUBLISH_FRAMES {
            self.publish();
        }
    }
    /// Publish the meters' reading of the frames since the last one.
    fn publish(&mut self) {
        self.unpublished = 0;
        if let (Some(meters), Some((control, _))) = (&mut self.meters, &self.control) {
            let board = &mut self.board;
            let compressor = if board.chain.runs(PedalKind::BusCompressor) {
                board.bus_compressor.take_reduction()
            } else {
                0.0
            };
            let multiband = if board.chain.runs(PedalKind::Multiband) {
                board.multiband.take_reductions()
            } else {
                [0.0; 3]
            };
            let limiter = if board.chain.runs(PedalKind::Limiter) {
                board.limiter.take_reduction()
            } else {
                0.0
            };
            meters.publish(&control.meters, compressor, multiband, limiter);
        }
    }
    /// Complete delayed peak measurement after the last audible frame.
    /// This does not run the board or add samples to the loudness windows.
    pub(crate) fn finish(&mut self) {
        if self.unpublished > 0 {
            self.publish();
        }
        if let (Some(meters), Some((control, _))) = (&mut self.meters, &self.control) {
            meters.finish(&control.meters);
        }
    }
    /// Both boards on the same input, the old one fading out along a
    /// raised cosine. The two outputs are nearly the same sound, so their
    /// gains sum to one.
    fn crossfade(
        &mut self,
        left: f32,
        right: f32,
        keys: KeyFrame,
        previous_keys: KeyFrame,
    ) -> (f32, f32) {
        let (new_l, new_r) = self.board.process(left, right, keys);
        let (old_l, old_r) = self.previous.process(left, right, previous_keys);
        if self.warmup > 0 {
            self.warmup -= 1;
            return (old_l, old_r);
        }
        let progress = 1.0 - self.fade as f64 / FADE as f64;
        let weight = (0.5 - 0.5 * (std::f64::consts::PI * progress).cos()) as f32;
        self.fade -= 1;
        (
            old_l + (new_l - old_l) * weight,
            old_r + (new_r - old_r) * weight,
        )
    }
}

#[derive(Clone, Copy)]
struct CrossfadeSlots {
    active: [Option<Option<usize>>; 4],
    previous: [Option<Option<usize>>; 4],
}

fn build_key_frame(
    keys: &crate::ducker::Keys,
    slots: [Option<Option<usize>>; 4],
    frame: usize,
    gain: f32,
) -> KeyFrame {
    slots.map(|slot| {
        slot.map(|slot| {
            let (key_left, key_right) = keys.frame(slot, frame);
            (key_left * gain, key_right * gain)
        })
    })
}
