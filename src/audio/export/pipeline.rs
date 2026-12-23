//! The song of an export as stages on threads: the mix, the effect and the
//! return of each FX bus, the master pedalboard, and the file. Each stage
//! goes through the blocks in order with its own histories, so the sound is
//! the same bit for bit as in one pass after the other.
use super::{KeyDelay, Mix, RenderState};
use crate::{
    ducker::Keys,
    fx::{BUSES, DryStage, OutputStage, ReturnBlock, ReturnsProcessor, SourceStage, Stages},
    master::MasterProcessor,
};
use std::{
    sync::{
        Arc,
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    thread::Scope,
};

/// The finished blocks that wait between two stages. A stage that is ahead
/// waits, so the memory stays the same for any length of song.
const WAITING: usize = 2;

/// A block of the song as the mix leaves it.
struct SongBlock {
    position: u64,
    samples: Vec<f32>,
    sends: Vec<f32>,
    /// The key tracks, as `Keys::audio` holds them.
    keys: Vec<f32>,
}

impl SongBlock {
    fn keys<'a>(&'a self, mix: &'a Mix) -> Keys<'a> {
        if self.keys.is_empty() {
            return Keys::NONE;
        }
        Keys {
            tracks: &mix.key_tracks,
            audio: &self.keys,
        }
    }
}

/// The last stage before the file: the sum of the dry mix and the returns,
/// and the master pedalboard.
struct Board<'a> {
    /// `None` without buses.
    dry: Option<DryStage<'a>>,
    key_delay: &'a mut KeyDelay,
    master: &'a mut MasterProcessor,
}

impl Board<'_> {
    fn finish(&mut self, mix: &Mix, block: &SongBlock, returns: &[ReturnBlock]) -> Vec<f32> {
        let mut samples = block.samples.clone();
        if let Some(dry) = &mut self.dry {
            dry.process(&mut samples, returns);
        }
        let frames = samples.len() / 2;
        let keys = self
            .key_delay
            .delay(block.keys(mix), &mix.key_tracks, frames);
        self.master.process_keyed(&mut samples, keys);
        samples
    }
}

impl Mix {
    /// Render every frame of the song and hand the finished blocks to
    /// `write` on this thread. `returns`, `key_delay`, and `master` then
    /// hold their histories at the song's end. After an error of `write`,
    /// each stage ends when it finds that the next one has gone.
    pub(super) fn render_song(
        &self,
        returns: Option<&mut ReturnsProcessor>,
        key_delay: &mut KeyDelay,
        master: &mut MasterProcessor,
        mut write: impl FnMut(&[f32]) -> Result<(), String>,
    ) -> Result<(), String> {
        std::thread::scope(|scope| {
            let sending = returns.is_some();
            let (feed, mixed) = sync_channel(WAITING);
            let (mut feeds, mut wet) = (vec![feed], Vec::new());
            let dry = returns.map(|returns| {
                let Stages { dry, buses } = returns.stages();
                for (source, output) in buses {
                    let (feed, returned) = self.spawn_bus(scope, source, output);
                    feeds.push(feed);
                    wet.push(returned);
                }
                dry
            });
            scope.spawn(move || self.mix_song(&feeds, sending));
            let mut board = Board {
                dry,
                key_delay,
                master,
            };
            let (finished, ready) = sync_channel(WAITING);
            scope.spawn(move || {
                for block in mixed {
                    let Some(returns) = next_of_each(&wet) else {
                        return;
                    };
                    if finished.send(board.finish(self, &block, &returns)).is_err() {
                        return;
                    }
                }
            });
            ready
                .into_iter()
                .try_for_each(|block: Vec<f32>| write(&block))
        })
    }

    /// Run a bus on two threads: the way in for the song's blocks, and the
    /// way out for its returns.
    fn spawn_bus<'scope, 'env>(
        &'env self,
        scope: &'scope Scope<'scope, 'env>,
        mut source: SourceStage<'env>,
        mut output: OutputStage<'env>,
    ) -> (SyncSender<Arc<SongBlock>>, Receiver<ReturnBlock>) {
        let (feed, blocks) = sync_channel::<Arc<SongBlock>>(WAITING);
        let (sounded, sounds) = sync_channel(WAITING);
        let (returned, returns) = sync_channel(WAITING);
        scope.spawn(move || {
            pass_on(blocks, &sounded, |block| {
                let sound = source.process(&block.sends, block.samples.len() / 2);
                (block, sound)
            });
        });
        scope.spawn(move || {
            pass_on(sounds, &returned, |(block, sound)| {
                output.process(&sound, &block.keys(self), self.lanes(block.position))
            });
        });
        (feed, returns)
    }

    /// Mix the song block by block for every stage in `feeds`.
    fn mix_song(&self, feeds: &[SyncSender<Arc<SongBlock>>], sending: bool) {
        let mut state = RenderState::default();
        let mut position = 0;
        while position < self.frames {
            let frames = (self.frames - position).min(Self::EXPORT_BLOCK) as usize;
            let mut samples = vec![0.0; frames * 2];
            let mut sends = vec![0.0; if sending { frames * 2 * BUSES } else { 0 }];
            let feed = sending.then_some(&mut sends[..]);
            self.read_block_on_threads(position, &mut samples, feed, &mut state);
            let block = Arc::new(SongBlock {
                position,
                samples,
                sends,
                keys: self.key_block(&state, frames).audio.to_vec(),
            });
            if feeds.iter().any(|feed| feed.send(block.clone()).is_err()) {
                return;
            }
            position += frames as u64;
        }
    }
}

/// Run `work` on each block until no more come or nothing takes them.
fn pass_on<T, R>(blocks: Receiver<T>, next: &SyncSender<R>, mut work: impl FnMut(T) -> R) {
    for block in blocks {
        if next.send(work(block)).is_err() {
            return;
        }
    }
}

/// The next block of every bus, or `None` when a bus has stopped.
fn next_of_each(buses: &[Receiver<ReturnBlock>]) -> Option<Vec<ReturnBlock>> {
    buses.iter().map(|bus| bus.recv().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        audio::{Pcm, mix_with_samples},
        engine::{Editor, Project},
        fx::{Echoform, Module},
        master::MasterChain,
    };

    #[test]
    fn a_failed_write_ends_every_stage_and_gives_its_error() {
        let mut editor = Editor::new(Project::default());
        editor.place(1, 0, 0, 4096).unwrap();
        let mut project = editor.project().clone();
        project.tracks[0].sends[0] = 1.0;
        project.fx.buses[0].module = Module::EchoformDelay(Echoform::default());
        let source = Pcm {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![0.5; 10_000],
        };
        let mix = mix_with_samples(&project, &[(1, source)].into()).unwrap();
        // More blocks than wait between all the stages.
        assert!(mix.frames() / Mix::EXPORT_BLOCK > 2 * 4 * WAITING as u64);
        let mut written = 0;
        let result = mix.render(&MasterChain::default(), &project.fx, |_| {
            written += 1;
            if written == 2 {
                Err("The disk is full.".into())
            } else {
                Ok(())
            }
        });
        assert_eq!(result, Err("The disk is full.".into()));
        assert_eq!(written, 2);
    }
}
