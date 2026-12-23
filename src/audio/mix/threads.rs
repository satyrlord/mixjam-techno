//! The mix of an export, spread over threads. A thread shapes a track alone
//! over a whole block, and then each thread adds up all the tracks over a
//! part of the block. Each sample adds its tracks in the order of
//! `Mix::mix_keyed`, so the sound is the same bit for bit.
use super::{Mix, RenderState, TrackChain};
use crate::{
    audio::{
        frames::{ChainState, Ramp},
        prepare::in_parallel,
    },
    drive, ducker,
    fx::BUSES,
};
use std::sync::{Mutex, PoisonError};

/// The frames that one thread adds up at a time.
const SLICE: usize = 8192;

/// A chain with the histories that it alone changes.
struct Work<'a> {
    chain: &'a TrackChain,
    history: &'a mut ChainState,
    drive: Option<&'a mut drive::State>,
    /// The key's level at each frame of the block, and the ducker's history.
    duck: Option<(&'a [f32], &'a mut ducker::State)>,
}

/// A key track over one block.
struct Key {
    audio: Vec<f32>,
    /// Its level at each frame without the master gain, for track duckers.
    level: Vec<f32>,
}

impl Work<'_> {
    /// The chain's sound over `frames` frames from `first_frame`.
    fn shape(&mut self, first_frame: u64, frames: usize, level: &Ramp) -> Vec<f32> {
        let mut sound = vec![0.0; frames * 2];
        for (number, buffer) in sound.chunks_mut(TrackChain::CHUNK * 2).enumerate() {
            let offset = number * TrackChain::CHUNK;
            let duck = self
                .duck
                .as_mut()
                .map(|(keys, history)| (&keys[offset..offset + buffer.len() / 2], &mut **history));
            self.chain.shape(
                first_frame + offset as u64..u64::MAX,
                buffer,
                level,
                duck,
                self.history,
                self.drive.as_deref_mut(),
            );
        }
        sound
    }
}

/// Run `work` on every item on threads of their own, for the items that
/// `work` changes.
fn change_in_parallel<T: Send, R: Send>(
    items: impl Iterator<Item = T>,
    work: impl Fn(&mut T) -> R + Sync,
) -> Vec<R> {
    let items: Vec<Mutex<T>> = items.map(Mutex::new).collect();
    in_parallel(&items, |item| {
        work(&mut item.lock().unwrap_or_else(PoisonError::into_inner))
    })
}

impl Mix {
    /// `read_block` for an export, which has no live levels, no loop, and no
    /// meters.
    pub(in crate::audio) fn read_block_on_threads(
        &self,
        first_frame: u64,
        out: &mut [f32],
        sends: Option<&mut [f32]>,
        state: &mut RenderState,
    ) {
        debug_assert!(state.live.is_none() && state.loop_region.is_none());
        self.begin_block(first_frame, state);
        let frames = out.len() / 2;
        let levels = &state.levels;
        let mut drives: Vec<_> = state.drives.iter_mut().map(Some).collect();
        let mut drive_of = |chain: &TrackChain| {
            let (_, slot) = chain.drive.as_ref()?;
            drives[*slot].take()
        };
        let key_works = self
            .keys
            .iter()
            .zip(&mut state.keys)
            .map(|(chain, history)| Work {
                chain,
                history,
                drive: drive_of(chain),
                duck: None,
            });
        let keys = change_in_parallel(key_works, |work| {
            let audio = work.shape(first_frame, frames, &levels[work.chain.track]);
            let level = self.key_levels(first_frame, &audio, &state.master_gain);
            Key { audio, level }
        });
        if self.side {
            interleave(&keys, &mut state.key_audio);
        }
        let works = (self.chains.iter().zip(&mut state.chains))
            .zip(&mut state.duckers)
            .map(|((chain, history), ducker)| Work {
                chain,
                history,
                drive: drive_of(chain),
                duck: chain
                    .ducker
                    .map(|(_, slot)| (keys[slot].level.as_slice(), ducker)),
            });
        let sounds = change_in_parallel(works, |work| {
            work.shape(first_frame, frames, &levels[work.chain.track])
        });
        self.add_up(first_frame, out, sends, levels, &sounds);
        state.next_frame = Some(first_frame + frames as u64);
    }

    fn key_levels(&self, first_frame: u64, audio: &[f32], master_gain: &Ramp) -> Vec<f32> {
        audio
            .as_chunks::<2>()
            .0
            .iter()
            .zip(first_frame..)
            .map(|(&frame, at)| Self::key_level(frame, master_gain.at(at, 0)))
            .collect()
    }

    /// Fill `out` and `sends` with the voices and the chains' `sounds`.
    fn add_up(
        &self,
        first_frame: u64,
        out: &mut [f32],
        sends: Option<&mut [f32]>,
        levels: &[Ramp],
        sounds: &[Vec<f32>],
    ) {
        let mut sends = sends.map(|sends| sends.chunks_mut(SLICE * 2 * BUSES));
        let slices = out
            .chunks_mut(SLICE * 2)
            .enumerate()
            .map(|(number, out)| (number * SLICE, out, sends.as_mut().and_then(Iterator::next)));
        change_in_parallel(slices, |(offset, out, sends)| {
            let at = first_frame + *offset as u64;
            out.fill(0.0);
            if let Some(sends) = sends {
                sends.fill(0.0);
            }
            for voice in &self.voices {
                voice.add(at, out, sends.as_deref_mut(), &levels[voice.track]);
            }
            for (chain, sound) in self.chains.iter().zip(sounds) {
                let sound = &sound[*offset * 2..*offset * 2 + out.len()];
                chain.pour(at, sound, out, sends.as_deref_mut());
            }
        });
    }
}

/// Keep the key tracks as `Keys::audio` holds them.
fn interleave(keys: &[Key], audio: &mut Vec<f32>) {
    let samples = keys.iter().map(|key| key.audio.len()).sum();
    if audio.len() < samples {
        audio.resize(samples, 0.0);
    }
    for (slot, key) in keys.iter().enumerate() {
        for (out, frame) in audio
            .chunks_exact_mut(2 * keys.len())
            .zip(key.audio.as_chunks::<2>().0)
        {
            out[2 * slot..2 * slot + 2].copy_from_slice(frame);
        }
    }
}
