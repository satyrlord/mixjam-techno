//! Decodes a preset's backdrop PNGs. The next landscape is decoded on
//! its own thread ahead of the swap, so the swap's downbeat does not wait.

use super::shaders::BackdropFiles;
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// RGBA8 texels (`color`, `mask`, or 1-tap `surface` map: `R` = occlusion depth,
/// `G`/`B` = tangent-space normal X/Y, `A` = cavity AO) with the bottom row first.
pub(super) struct Texels {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) rgba: Vec<u8>,
}

pub(super) struct DecodedBackdrop {
    pub(super) color: Texels,
    pub(super) mask: Texels,
    pub(super) depth: Option<Texels>,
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

fn decode_depth(name: Option<&str>) -> Result<Option<Texels>, String> {
    let Some(name) = name else {
        return Ok(None);
    };
    let surface = load_texels(name)?;
    if surface.width < 512 || surface.height < 288 {
        return Err(format!(
            "Surface map {name} is too small ({}x{}).",
            surface.width, surface.height
        ));
    }
    Ok(Some(surface))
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
    let depth = decode_depth(files.depth)?;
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
            assert_eq!((color.width, color.height), (3840, 2160), "{}", preset.name);
            let texels = (color.width * color.height * 4) as usize;
            assert_eq!(color.rgba.len(), texels);
            assert_eq!(mask.rgba.len(), texels);
            assert!(
                mask.rgba.iter().any(|&v| v > 128),
                "{} mask is empty",
                preset.name
            );
            let depth = depth.expect("every landscape preset has a surface map");
            assert_eq!((depth.width, depth.height), (1920, 1080), "{}", preset.name);
            assert_eq!(depth.rgba.len(), (depth.width * depth.height * 4) as usize);
            let pixels = depth.rgba.as_chunks::<4>().0;
            // The camera, particles and gate light must agree on the portal plane.
            let [u, v] = preset.gate.expect(preset.name).uv;
            let x = (u * depth.width as f32) as usize;
            let y = (v * depth.height as f32) as usize;
            let center = pixels[y * depth.width as usize + x][0];
            assert!(
                matches!(center, 127 | 128),
                "{}: depth {center}",
                preset.name
            );
            let n = pixels.len() as u64;
            let (mut min_r, mut max_r) = (u8::MAX, 0_u8);
            let (mut min_g, mut max_g) = (u8::MAX, 0_u8);
            let (mut min_b, mut max_b) = (u8::MAX, 0_u8);
            let (mut min_a, mut max_a) = (u8::MAX, 0_u8);
            let (mut sum_g, mut sum_b) = (0_u64, 0_u64);
            for p in pixels {
                min_r = min_r.min(p[0]);
                max_r = max_r.max(p[0]);
                min_g = min_g.min(p[1]);
                max_g = max_g.max(p[1]);
                min_b = min_b.min(p[2]);
                max_b = max_b.max(p[2]);
                min_a = min_a.min(p[3]);
                max_a = max_a.max(p[3]);
                sum_g += u64::from(p[1]);
                sum_b += u64::from(p[2]);
            }
            assert!(
                min_r < 40 && max_r > 200,
                "{} occlusion depth range too narrow: [{min_r}, {max_r}]",
                preset.name
            );
            let mean_g = sum_g / n;
            let mean_b = sum_b / n;
            assert!(
                (112..=144).contains(&mean_g) && (112..=144).contains(&mean_b),
                "{} surface normal mean off-neutral: ({mean_g}, {mean_b})",
                preset.name
            );
            assert!(
                max_g - min_g > 30 && max_b - min_b > 30,
                "{} normal span degenerate: dx={}, dy={}",
                preset.name,
                max_g - min_g,
                max_b - min_b
            );
            assert!(
                min_a >= 50 && max_a >= 220,
                "{} AO channel out of range: [{min_a}, {max_a}]",
                preset.name
            );
        }
    }

    #[test]
    fn river_and_harbor_motion_stops_at_the_bank() {
        // Pixel positions on the original photos, before the loader flips the rows.
        for (id, dry, water) in [
            (37, (2270, 1520), (2640, 1670)),
            (41, (1750, 1210), (1750, 1490)),
            (42, (3550, 1440), (2350, 1460)),
        ] {
            let preset = &PRESETS[id];
            let files = preset.backdrop.unwrap();
            let mask = load_texels(files.mask).unwrap();
            let green = |(x, y): (usize, usize)| {
                let row = mask.height as usize - 1 - y;
                mask.rgba[(row * mask.width as usize + x) * 4 + 1]
            };
            assert_eq!(green(dry), 0, "{} moved dry land", preset.name);
            assert!(green(water) > 128, "{} lost water", preset.name);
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
    fn sunset_drive_separates_oncoming_and_receding_traffic_below_the_gate() {
        let files = PRESETS[24].backdrop.unwrap();
        let mask = decode(files).unwrap().mask;
        assert_eq!((mask.width, mask.height), (3840, 2160));
        // The loader flips the image. At the bend the center stripe is at x = 1962.
        let pixels = mask.rgba.as_chunks::<4>().0;
        let row = &pixels.as_chunks::<3840>().0[359];
        assert!(row[..1962].iter().any(|p| p[1] > 200));
        assert!(row[1962..].iter().any(|p| p[2] > 200));
        assert!(row[..1962].iter().all(|p| p[2] == 0));
        assert!(row[1962..].iter().all(|p| p[1] == 0));
        assert!(row.iter().all(|p| p[0] == 0));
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
