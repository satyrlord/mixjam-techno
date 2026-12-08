//! Decodes a preset's backdrop PNGs. The next landscape is decoded on
//! its own thread ahead of the swap, so the swap's downbeat does not wait.

use super::shaders::BackdropFiles;
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// RGBA texels with the bottom row first, as OpenGL reads them.
pub(super) struct Texels {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) rgba: Vec<u8>,
}

/// Single-channel `R8` depth texels (`0` = far, `255` = near), bottom row first.
pub(super) struct DepthTexels {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) r8: Vec<u8>,
}

pub(super) struct DecodedBackdrop {
    pub(super) color: Texels,
    pub(super) mask: Texels,
    pub(super) depth: Option<DepthTexels>,
}

type Decoded = Result<DecodedBackdrop, String>;

/// Decode a runtime Visualizer scene PNG flipped vertically so `uv.y = 0` is
/// the bottom edge and `uv.y = 1` is the top edge in OpenGL texture space.
fn load_flipped_image(name: &str) -> Result<image::DynamicImage, String> {
    let bytes = mixjam_techno::application::read_visualizer_asset(name)?;
    image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
        .map_err(|error| format!("Cannot decode visualizer asset {name}: {error}"))
        .map(|image| image.flipv())
}

fn load_texels(name: &str) -> Result<Texels, String> {
    let image = load_flipped_image(name)?.into_rgba8();
    Ok(Texels {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    })
}

fn load_depth_texels(name: &str) -> Result<DepthTexels, String> {
    let image = load_flipped_image(name)?.to_luma8();
    Ok(DepthTexels {
        width: image.width(),
        height: image.height(),
        r8: image.into_raw(),
    })
}

fn decode(files: BackdropFiles) -> Decoded {
    let color = load_texels(files.color)?;
    let mask = load_texels(files.mask)?;
    if !matching_sizes(&color, &mask) {
        return Err(format!(
            "Backdrop {} and mask {} must have the same size.",
            files.color, files.mask
        ));
    }
    let depth = match files.depth {
        Some(name) => {
            let depth = load_depth_texels(name)?;
            if depth.width < 512 || depth.height < 288 {
                return Err(format!(
                    "Depth map {name} is too small ({}x{}).",
                    depth.width, depth.height
                ));
            }
            Some(depth)
        }
        None => None,
    };
    Ok(DecodedBackdrop { color, mask, depth })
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
            let DecodedBackdrop { color, mask, depth } = decode(files).unwrap();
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
            let depth = depth.expect("every landscape preset has a depth map");
            assert_eq!(depth.r8.len(), (depth.width * depth.height) as usize);
            let min = *depth.r8.iter().min().unwrap();
            let max = *depth.r8.iter().max().unwrap();
            assert!(
                min < 40 && max > 200,
                "{} depth range too narrow: [{min}, {max}]",
                preset.name
            );
        }
    }

    #[test]
    fn old_town_mask_keeps_lake_and_village_light_channels() {
        let files = PRESETS[7].backdrop.unwrap();
        let mask = decode(files).unwrap().mask;
        let pixels = mask.rgba.as_chunks::<4>().0;
        assert!(
            pixels.iter().any(|pixel| pixel[1] > 0),
            "lakeside water mask is empty"
        );
        assert!(
            pixels.iter().any(|pixel| pixel[2] > 0),
            "village light mask is empty"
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
