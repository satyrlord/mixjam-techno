//! The return stage of an offline render as separate stages, so that an
//! export can run each on a thread of its own. Every stage goes through the
//! blocks of the song in order and gives the frames that
//! `ReturnsProcessor::process_at` gives.
use super::{
    KeySlot, Kind, Lanes, Output, Path, ReturnsProcessor, Sound, Source, SourceFrame, delay_sample,
    lane_at, send_pair,
};
use crate::{ducker::Keys, fx::RenderQuality, fx::parts::Line};

/// The stages of an offline processor, which borrow its state: after the
/// last block the processor goes on from there.
pub(crate) struct Stages<'a> {
    pub(crate) dry: DryStage<'a>,
    /// The two stages of each bus with an effect, in the order of the buses.
    pub(crate) buses: Vec<(SourceStage<'a>, OutputStage<'a>)>,
}

/// One block of a bus between its two stages.
pub(crate) struct SourceBlock(Vec<SourceFrame>);

/// One block of a bus's return, frame by frame.
pub(crate) struct ReturnBlock(Vec<[f64; 2]>);

/// Runs a bus's sends through its effect.
pub(crate) struct SourceStage<'a> {
    index: usize,
    source: &'a mut Source,
}

/// Runs a bus's wet sound through its return level, limiter, and ducker.
pub(crate) struct OutputStage<'a> {
    index: usize,
    output: &'a mut Output,
    duck_key: u8,
    path: Path,
    lane_offset: isize,
}

/// Delays the dry mix by the latency of the buses and adds their returns.
pub(crate) struct DryStage<'a> {
    latency: usize,
    delay: &'a mut [Line; 2],
}

impl ReturnsProcessor {
    /// The stages of an offline processor. A live one takes settings and
    /// cuts tails between blocks, which these stages do not.
    pub(crate) fn stages(&mut self) -> Stages<'_> {
        debug_assert!(self.quality == RenderQuality::Offline && self.control.is_none());
        let buses = self
            .buses
            .iter_mut()
            .enumerate()
            .filter(|(_, bus)| bus.source.kind != Kind::Empty)
            .map(|(index, bus)| {
                let output = OutputStage {
                    index,
                    duck_key: bus.duck_key(),
                    path: bus.source.path(),
                    lane_offset: bus.source.lane_offset(),
                    output: &mut bus.output,
                };
                let source = SourceStage {
                    index,
                    source: &mut bus.source,
                };
                (source, output)
            })
            .collect();
        Stages {
            dry: DryStage {
                latency: self.dry_latency,
                delay: &mut self.dry_delay,
            },
            buses,
        }
    }
}

impl SourceStage<'_> {
    /// The effect over one block of `frames` frames of the buses' sends.
    pub(crate) fn process(&mut self, sends: &[f32], frames: usize) -> SourceBlock {
        let block = (0..frames).map(|at| {
            let (left, right) = send_pair(Some(sends), at, self.index);
            let frame = self.source.frame(left, right);
            if frame.sound == Sound::Last {
                self.source.silence();
            }
            frame
        });
        SourceBlock(block.collect())
    }
}

impl OutputStage<'_> {
    /// The return of one block, with the key tracks and the return lanes
    /// from the block's first frame.
    pub(crate) fn process(
        &mut self,
        block: &SourceBlock,
        keys: &Keys,
        lanes: Lanes,
    ) -> ReturnBlock {
        let mut slot = KeySlot::new(keys, self.duck_key);
        let returns = block.0.iter().enumerate().map(|(at, &frame)| {
            let key = slot.frame(keys, self.duck_key, at);
            let lane = lane_at(lanes, self.index, at, self.lane_offset);
            let (left, right, ..) = self.output.frame(frame, key, lane, self.path);
            if frame.sound == Sound::Last {
                self.output.silence();
            }
            [left, right]
        });
        ReturnBlock(returns.collect())
    }
}

impl DryStage<'_> {
    /// Add the returns of every bus, in order, to one block of the dry mix.
    pub(crate) fn process(&mut self, block: &mut [f32], returns: &[ReturnBlock]) {
        for (at, out) in block.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let mut sum = out.map(f64::from);
            if self.latency > 0 {
                for (line, value) in self.delay.iter_mut().zip(&mut sum) {
                    *value = delay_sample(line, *value, self.latency);
                }
            }
            for bus in returns {
                sum[0] += bus.0[at][0];
                sum[1] += bus.0[at][1];
            }
            *out = sum.map(|value| value as f32);
        }
    }
}
