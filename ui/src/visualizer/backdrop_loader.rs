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
fn load_texels(name: &str) -> Result<Texels, String> {
    let bytes = mixjam_techno::application::read_visualizer_asset(name)?;
    let mut image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
        .map_err(|error| format!("Cannot decode visualizer asset {name}: {error}"))?
        .into_rgba8();
    image::imageops::flip_vertical_in_place(&mut image);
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
    /// A switch to a cached scene may leave no further requests to drain a
    /// completed job. Release its texels as soon as the worker finishes.
    pub(super) fn keep_only(&mut self, wanted: impl FnOnce(BackdropFiles) -> bool) {
        if let Some((files, receive)) = &self.job
            && !wanted(*files)
            && !matches!(receive.try_recv(), Err(TryRecvError::Empty))
        {
            self.job = None;
        }
    }

    /// Reconsider the latest request each frame. Keep one decoder running,
    /// even if the user picks several scenes while a PNG is being read.
    pub(super) fn poll(&mut self, files: BackdropFiles) -> Option<Decoded> {
        if let Some((have, receive)) = &self.job {
            let result = match receive.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => Err("The backdrop decoder stopped.".into()),
            };
            let wanted = *have == files;
            self.job = None;
            if wanted {
                return Some(result);
            }
        }
        let (send, receive) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("visualizer-backdrop".to_owned())
            .spawn(move || {
                let _ = send.send(decode(files));
            });
        if let Err(error) = spawned {
            return Some(Err(format!("Cannot start the backdrop decoder. {error}")));
        }
        self.job = Some((files, receive));
        None
    }

    /// Offline export cannot skip a scene while it loads.
    pub(super) fn wait(&mut self, files: BackdropFiles) -> Decoded {
        if let Some((have, receive)) = self.job.take() {
            let result = receive.recv();
            if have == files {
                return result.map_err(|_| "The backdrop decoder stopped.")?;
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
    fn amber_loop_keeps_the_surround_and_gate_black() {
        let preset = PRESETS.iter().find(|p| p.name == "Amber Loop").unwrap();
        let image = load_texels(preset.backdrop.unwrap().color).unwrap();
        let pixels = image.rgba.as_chunks::<4>().0;
        // Check the entire areas where stray reflections appeared, in 4K source coordinates.
        let rows = pixels.as_chunks::<3840>().0;
        for (columns, lines) in [
            (0..3840, 0..225),
            (0..480, 225..1900),
            (2990..3840, 600..810),
            (3280..3840, 810..2072),
            (1949..2013, 1326..1390),
        ] {
            for y in lines {
                let area = &rows[rows.len() - 1 - y][columns.clone()];
                assert!(
                    area.iter().all(|p| *p == [0, 0, 0, 255]),
                    "Stray light in Amber Loop at {columns:?}, row {y}"
                );
            }
        }
    }

    #[test]
    fn gate_edges_fit_inside_the_painted_stone_openings() {
        for id in [7, 14, 15, 16, 17, 18, 25, 26, 28, 29] {
            let preset = &PRESETS[id];
            let gate = preset.gate.unwrap();
            let color = load_texels(preset.backdrop.unwrap().color).unwrap();
            let x = gate.uv[0] * color.width as f32;
            let y = (gate.uv[1] * color.height as f32) as usize;
            let half = gate.half[0] * color.height as f32;
            let pixels = color.rgba.as_chunks::<4>().0;
            // Compare the passage to the masonry on each side at mid-height.
            let light = |offset: f32| {
                let column = (x + offset * half).round() as usize;
                let sum: u32 = (y - 4..y + 4)
                    .map(|row| u32::from(pixels[row * color.width as usize + column][1]))
                    .sum();
                sum / 8
            };
            for side in [-1.0, 1.0] {
                let inside = light(0.9 * side);
                let outside = light(1.25 * side);
                assert!(
                    inside + 8 < outside,
                    "{}: {inside} vs {outside}",
                    preset.name
                );
            }
        }
    }

    #[test]
    fn shore_gate_thresholds_stay_on_dry_ground() {
        for id in [21, 40, 42, 44, 46] {
            let preset = &PRESETS[id];
            let gate = preset.gate.unwrap();
            let mask = load_texels(preset.backdrop.unwrap().mask).unwrap();
            let x = (gate.uv[0] * mask.width as f32).round() as usize;
            let y = ((gate.uv[1] - gate.half[1]) * mask.height as f32).round() as usize;
            let half = (gate.half[0] * mask.height as f32).round() as usize;
            let center = y * mask.width as usize + x;
            let pixels = mask.rgba.as_chunks::<4>().0;
            let sill = &pixels[center - half..=center + half];
            assert!(sill.iter().all(|pixel| pixel[1] < 16), "{}", preset.name);
        }
    }

    #[test]
    fn river_and_harbor_motion_stops_at_the_bank() {
        // Pixel positions on the original photos, before the loader flips the rows.
        for (id, dry, water) in [
            (37, (2270, 1520), (2640, 1670)),
            (41, (1750, 1210), (1750, 1490)),
            (42, (3550, 1440), (2350, 1460)),
            (46, (1884, 1254), (1884, 1500)),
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
    fn basalt_surf_mist_crosses_the_cave_and_spray_reaches_the_threshold() {
        let files = PRESETS[34].backdrop.unwrap();
        let mask = load_texels(files.mask).unwrap();
        let pixels = mask.rgba.as_chunks::<4>().0;
        // Sample 4K source rows before the vertical flip. An arch-shaped
        // cutout in the mist made a second doorway around the active gate.
        let row = |y: usize| &pixels[(mask.height as usize - 1 - y) * mask.width as usize..];
        let mist = &row(1044)[1770..2120];
        assert!(mist.iter().all(|p| p[3] > 128));
        assert_eq!(row(1044)[1945][1], 0, "surf on the rock face");
        assert!(row(1150)[1945][1] > 128, "missing surf at the threshold");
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
    fn a_replaced_request_waits_for_the_running_decoder_and_skips_stale_results() {
        let current = PRESETS[14].backdrop.unwrap();
        let skipped = PRESETS[15].backdrop.unwrap();
        let newest = PRESETS[16].backdrop.unwrap();
        let (send, receive) = mpsc::channel();
        let mut loader = BackdropLoader {
            job: Some((current, receive)),
        };
        assert!(loader.poll(skipped).is_none());
        assert!(loader.poll(newest).is_none());
        assert_eq!(loader.job.as_ref().unwrap().0, current);
        send.send(Err("obsolete".into())).unwrap();
        assert!(loader.poll(newest).is_none());
        assert_eq!(loader.job.as_ref().unwrap().0, newest);
        assert_eq!(loader.wait(newest).unwrap().color.width, 3840);
    }

    #[test]
    fn a_completed_backdrop_is_released_if_the_stage_no_longer_needs_it() {
        let files = PRESETS[14].backdrop.unwrap();
        let (send, receive) = mpsc::channel();
        let mut loader = BackdropLoader {
            job: Some((files, receive)),
        };
        loader.keep_only(|_| false);
        assert!(loader.job.is_some(), "keep the running decoder bounded");
        send.send(Err("unused".into())).unwrap();
        loader.keep_only(|requested| requested == files);
        assert!(loader.job.is_some());
        loader.keep_only(|_| false);
        assert!(loader.job.is_none());
    }

    #[test]
    fn failed_decoder_reports_an_error_without_decoding_on_the_ui_thread() {
        let files = PRESETS[14].backdrop.unwrap();
        let mut loader = BackdropLoader {
            job: Some((files, mpsc::channel().1)),
        };
        let failure = loader.poll(files).unwrap().err().unwrap();
        assert!(failure.contains("stopped"));
        assert!(loader.job.is_none());
    }

    #[test]
    fn a_requested_backdrop_arrives_from_its_thread() {
        let files = PRESETS[14].backdrop.unwrap();
        let other = PRESETS[15].backdrop.unwrap();
        let mut loader = BackdropLoader::default();
        assert!(loader.poll(files).is_none());
        let loaded = loader.wait(files).unwrap();
        let bytes = mixjam_techno::application::read_visualizer_asset(files.color).unwrap();
        let expected = image::load_from_memory(&bytes)
            .unwrap()
            .flipv()
            .into_rgba8();
        assert_eq!(loaded.color.rgba, expected.into_raw());
        assert!(loader.job.is_none());

        assert!(loader.poll(other).is_none());
        while loader.job.is_some() {
            if let Some(result) = loader.poll(other) {
                assert!(result.unwrap().color.width >= 1024);
            }
            std::thread::yield_now();
        }
    }
}
