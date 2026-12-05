//! Decodes a preset's backdrop PNGs. The next landscape's pair is decoded on
//! its own thread ahead of the swap, so the swap's downbeat does not wait.

use super::shaders::BackdropFiles;
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// RGBA texels with the bottom row first, as OpenGL reads them.
pub(super) struct Texels {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) rgba: Vec<u8>,
}

pub(super) struct DecodedBackdrop {
    pub(super) color: Texels,
    pub(super) mask: Texels,
}

type Decoded = Result<DecodedBackdrop, String>;

/// Decode a runtime Visualizer scene PNG flipped vertically so `uv.y = 0` is
/// the bottom edge and `uv.y = 1` is the top edge in OpenGL texture space.
fn load_texels(name: &str) -> Result<Texels, String> {
    let bytes = mixjam_techno::application::read_visualizer_asset(name)?;
    let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
        .map_err(|error| format!("Cannot decode visualizer asset {name}: {error}"))?
        .flipv()
        .into_rgba8();
    Ok(Texels {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    })
}

fn decode(files: BackdropFiles) -> Decoded {
    let color = load_texels(files.color)?;
    let mask = load_texels(files.mask)?;
    matching_sizes(&color, &mask)
        .then_some(DecodedBackdrop { color, mask })
        .ok_or_else(|| {
            format!(
                "Backdrop {} and mask {} must have the same size.",
                files.color, files.mask
            )
        })
}

fn matching_sizes(color: &Texels, mask: &Texels) -> bool {
    (color.width, color.height) == (mask.width, mask.height)
}

#[derive(Default)]
pub(super) struct BackdropLoader {
    job: Option<(BackdropFiles, Receiver<Decoded>)>,
}

impl BackdropLoader {
    /// Decode `files` on a thread, unless that job already runs. A job for
    /// other files is dropped. Without a thread, `wait` decodes later.
    pub(super) fn request(&mut self, files: BackdropFiles) {
        if self.job.as_ref().is_some_and(|(have, _)| *have == files) {
            return;
        }
        let (send, receive) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("visualizer-backdrop".to_owned())
            .spawn(move || {
                // The window may be gone, which drops the receiver.
                let _ = send.send(decode(files));
            });
        self.job = spawned.is_ok().then_some((files, receive));
    }

    /// The decoded `files`, once their job is done.
    pub(super) fn ready(&mut self, files: BackdropFiles) -> Option<Decoded> {
        let (have, receive) = self.job.as_ref()?;
        if *have != files {
            return None;
        }
        let result = match receive.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => decode(files),
        };
        self.job = None;
        Some(result)
    }

    /// The decoded `files` now: from their job, or decoded here.
    pub(super) fn wait(&mut self, files: BackdropFiles) -> Decoded {
        if let Some((have, receive)) = &self.job
            && *have == files
        {
            let result = receive.recv();
            self.job = None;
            if let Ok(result) = result {
                return result;
            }
        }
        decode(files)
    }
}

#[cfg(test)]
mod tests {
    use super::super::shaders::PRESETS;
    use super::*;

    #[test]
    fn backdrop_and_mask_assets_decode_with_matching_sizes() {
        for preset in &PRESETS {
            let Some(files) = preset.backdrop else {
                continue;
            };
            let DecodedBackdrop { color, mask } = decode(files).unwrap();
            assert_eq!(
                (color.width, color.height),
                (mask.width, mask.height),
                "{}",
                preset.name
            );
            assert!(
                color.width >= 1024 && color.height >= 576,
                "{}",
                preset.name
            );
            let texels = (color.width * color.height * 4) as usize;
            assert_eq!(color.rgba.len(), texels);
            assert_eq!(mask.rgba.len(), texels);
            assert!(
                mask.rgba.iter().any(|&v| v > 128),
                "{} mask is empty",
                preset.name
            );
        }
    }

    #[test]
    fn old_town_mask_keeps_tree_and_market_light_channels() {
        let files = PRESETS[7].backdrop.unwrap();
        let mask = decode(files).unwrap().mask;
        let pixels = mask.rgba.as_chunks::<4>().0;
        assert!(
            pixels.iter().any(|pixel| pixel[1] > 0),
            "tree mask is empty"
        );
        assert!(
            pixels.iter().any(|pixel| pixel[2] > 0),
            "market mask is empty"
        );
    }

    #[test]
    fn a_mask_from_another_backdrop_size_is_rejected() {
        let texels = |width, height| Texels {
            width,
            height,
            rgba: vec![0; (width * height * 4) as usize],
        };
        assert!(matching_sizes(&texels(2, 1), &texels(2, 1)));
        assert!(!matching_sizes(&texels(2, 1), &texels(1, 2)));
    }

    #[test]
    fn a_requested_backdrop_arrives_from_its_thread() {
        let files = PRESETS[14].backdrop.unwrap();
        let other = PRESETS[15].backdrop.unwrap();
        let mut loader = BackdropLoader::default();
        assert!(loader.ready(files).is_none(), "nothing was asked for");
        loader.request(files);
        assert!(loader.ready(other).is_none());
        let loaded = loader.wait(files).unwrap();
        assert_eq!(loaded.color.rgba, decode(files).unwrap().color.rgba);
        assert!(loader.job.is_none());

        loader.request(other);
        while loader.job.is_some() {
            if let Some(result) = loader.ready(other) {
                assert!(result.unwrap().color.width >= 1024);
            }
            std::thread::yield_now();
        }
    }
}
