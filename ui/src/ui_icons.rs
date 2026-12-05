//! Transparent PNG artwork. Texture handles live for one native egui context.
use eframe::egui::{self, TextureHandle, TextureId};

// The artwork has one prepared size. Paint one texel per physical pixel.
const ICON_PIXELS: usize = 20;

macro_rules! rail_png {
    ($name:literal) => {
        include_bytes!(concat!("../../assets/rail/20/", $name, ".png")).as_slice()
    };
}

const BRAND_PNG: &[u8] = include_bytes!("../../assets/app/40/mixjam-techno.png");
/// The Visualizer mask, rendered from the vector outline in
/// `tools/assets/render-tribal-mask.py` at four times the size of the icon, so
/// it stays sharp on a large stage.
const TRIBAL_MASK_PNG: &[u8] = include_bytes!("../../assets/app/1024/mixjam-techno.png");

pub(crate) fn load_tribal_mask_rgba() -> Result<(u32, u32, Vec<u8>), String> {
    let image = image::load_from_memory_with_format(TRIBAL_MASK_PNG, image::ImageFormat::Png)
        .map_err(|error| format!("Cannot load the bundled tribal mask: {error}"))?
        .into_rgba8();
    Ok((image.width(), image.height(), image.into_raw()))
}

fn pixel_rect(center: egui::Pos2, pixels: usize, pixels_per_point: f32) -> egui::Rect {
    let left = ((center.x * pixels_per_point - pixels as f32 / 2.0).round()) / pixels_per_point;
    let top = ((center.y * pixels_per_point - pixels as f32 / 2.0).round()) / pixels_per_point;
    egui::Rect::from_min_size(
        egui::pos2(left, top),
        egui::Vec2::splat(pixels as f32 / pixels_per_point),
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub(crate) enum RailIcon {
    Open,
    Save,
    SaveAs,
    Export,
    Import,
    Options,
    New,
    Mixer,
    Master,
    Erase,
    Delete,
    Effects,
    StepSynth,
    Edit,
    Stretch,
    Record,
    Undo,
    Redo,
    Help,
    AlbumReview,
    FxReturns,
    Visualizer,
    Recent,
}

impl RailIcon {
    pub(crate) const ALL: [Self; 23] = [
        Self::Open,
        Self::Save,
        Self::SaveAs,
        Self::Export,
        Self::Import,
        Self::Options,
        Self::New,
        Self::Mixer,
        Self::Master,
        Self::Erase,
        Self::Delete,
        Self::Effects,
        Self::StepSynth,
        Self::Edit,
        Self::Stretch,
        Self::Record,
        Self::Undo,
        Self::Redo,
        Self::Help,
        Self::AlbumReview,
        Self::FxReturns,
        Self::Visualizer,
        Self::Recent,
    ];

    pub(crate) fn label(self) -> &'static str {
        RAIL_ICON_META[self as usize].label
    }

    /// The name printed under the icon in the tool rail. Every name fits the
    /// rail at one size; a long one is shortened here, never shrunk. The
    /// accessible name and the tooltip keep the full `label`.
    pub(crate) fn rail_name(self) -> &'static str {
        match self {
            Self::AlbumReview => "Review",
            other => other.label(),
        }
    }

    /// The tooltip: what the action does, with its window name or shortcut.
    /// `label` stays the short accessible name.
    pub(crate) fn hint(self) -> &'static str {
        RAIL_ICON_META[self as usize].hint
    }

    pub(crate) fn is_toggle(self) -> bool {
        matches!(
            self,
            Self::Options
                | Self::Mixer
                | Self::Master
                | Self::Erase
                | Self::Effects
                | Self::StepSynth
                | Self::Edit
                | Self::Stretch
                | Self::AlbumReview
                | Self::FxReturns
                | Self::Visualizer
        )
    }

    fn bytes(self) -> &'static [u8] {
        RAIL_ICON_META[self as usize].bytes
    }
}

struct RailIconMeta {
    label: &'static str,
    hint: &'static str,
    bytes: &'static [u8],
}

const RAIL_ICON_META: [RailIconMeta; 23] = [
    RailIconMeta {
        label: "Open",
        hint: "Open a song (Ctrl+O)",
        bytes: rail_png!("open"),
    },
    RailIconMeta {
        label: "Save",
        hint: "Save the song (Ctrl+S)",
        bytes: rail_png!("save"),
    },
    RailIconMeta {
        label: "Save as",
        hint: "Save as a new song file (Ctrl+Shift+S)",
        bytes: rail_png!("save-as"),
    },
    RailIconMeta {
        label: "Export",
        hint: "Export the song as a stereo WAV",
        bytes: rail_png!("export"),
    },
    RailIconMeta {
        label: "Import",
        hint: "Import a WAV sound",
        bytes: rail_png!("import"),
    },
    RailIconMeta {
        label: "Options",
        hint: "Options: open or focus preferences (Ctrl+,)",
        bytes: rail_png!("options"),
    },
    RailIconMeta {
        label: "New",
        hint: "New song (Ctrl+N)",
        bytes: rail_png!("new"),
    },
    RailIconMeta {
        label: "Mixer",
        hint: "Mixer: show the track strips, or fold the lower panel",
        bytes: rail_png!("mixer"),
    },
    RailIconMeta {
        label: "Mastering",
        hint: "Mastering: show the master pedalboard, or fold the lower panel",
        bytes: rail_png!("master"),
    },
    RailIconMeta {
        label: "Erase",
        hint: "Erase: click clips to delete them (Esc ends)",
        bytes: rail_png!("erase"),
    },
    RailIconMeta {
        label: "Delete",
        hint: "Delete the selected clips (Delete)",
        bytes: rail_png!("delete"),
    },
    RailIconMeta {
        label: "Effects",
        hint: "Effects: show or close Effect Studio",
        bytes: rail_png!("effects"),
    },
    RailIconMeta {
        label: "Step synth",
        hint: "Step synth: show Step synth, or fold the lower panel",
        bytes: rail_png!("step-synth"),
    },
    RailIconMeta {
        label: "Edit",
        hint: "Edit: show or close Sample Editor",
        bytes: rail_png!("edit"),
    },
    RailIconMeta {
        label: "Stretch",
        hint: "Stretch: show or close Time Stretcher",
        bytes: rail_png!("stretch"),
    },
    RailIconMeta {
        label: "Recording destination",
        hint: "Recording destination",
        bytes: rail_png!("record"),
    },
    RailIconMeta {
        label: "Undo",
        hint: "Undo (Ctrl+Z)",
        bytes: rail_png!("undo"),
    },
    RailIconMeta {
        label: "Redo",
        hint: "Redo (Ctrl+Shift+Z or Ctrl+Y)",
        bytes: rail_png!("redo"),
    },
    RailIconMeta {
        label: "Help",
        hint: "Help (F1)",
        bytes: rail_png!("help"),
    },
    RailIconMeta {
        label: "Album Review",
        hint: "Album Review: show or close the album analyses",
        bytes: rail_png!("album-review"),
    },
    RailIconMeta {
        label: "FX returns",
        hint: "FX returns: show the four FX buses, or fold the lower panel",
        bytes: rail_png!("fx-returns"),
    },
    RailIconMeta {
        label: "Visualizer",
        hint: "Visualizer: open or close the Visualizer window (F9)",
        bytes: rail_png!("visualizer"),
    },
    RailIconMeta {
        label: "Recent files",
        hint: "Recent files: open one of the last ten songs (Ctrl+Shift+O)",
        bytes: rail_png!("recent"),
    },
];

pub(crate) struct RailIcons {
    textures: Vec<TextureHandle>,
    brand: TextureHandle,
}

impl RailIcons {
    pub(crate) fn load(ctx: &egui::Context) -> Result<Self, String> {
        let textures = RailIcon::ALL
            .into_iter()
            .map(|icon| {
                let mut image =
                    image::load_from_memory_with_format(icon.bytes(), image::ImageFormat::Png)
                        .map_err(|error| {
                            format!("Cannot load the bundled {} icon: {error}", icon.label())
                        })?
                        .into_rgba8();
                // Use the preserved artwork as an alpha mask. The view owns its color.
                for pixel in image.pixels_mut() {
                    pixel.0[..3].fill(255);
                }
                let size = [image.width() as usize, image.height() as usize];
                Ok(ctx.load_texture(
                    format!("rail-{}", icon.label()),
                    egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()),
                    egui::TextureOptions::NEAREST,
                ))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let brand = image::load_from_memory_with_format(BRAND_PNG, image::ImageFormat::Png)
            .map_err(|error| format!("Cannot load the bundled tribal mask: {error}"))?
            .into_rgba8();
        let brand = ctx.load_texture(
            "tribal-mask",
            egui::ColorImage::from_rgba_unmultiplied(
                [brand.width() as usize, brand.height() as usize],
                brand.as_raw(),
            ),
            egui::TextureOptions::NEAREST,
        );
        Ok(Self { textures, brand })
    }

    pub(crate) fn texture_id(&self, icon: RailIcon) -> TextureId {
        self.textures[icon as usize].id()
    }

    pub(crate) fn icon_rect(&self, ctx: &egui::Context, center: egui::Pos2) -> egui::Rect {
        pixel_rect(center, ICON_PIXELS, ctx.pixels_per_point())
    }

    /// Paint `icon` in `color`, centred on `center`.
    pub(crate) fn paint(
        &self,
        ui: &egui::Ui,
        icon: RailIcon,
        center: egui::Pos2,
        color: egui::Color32,
    ) {
        ui.painter().image(
            self.texture_id(icon),
            self.icon_rect(ui.ctx(), center),
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
            color,
        );
    }

    pub(crate) fn brand_image(&self, ui: &mut egui::Ui) -> egui::Response {
        let pixels = ICON_PIXELS * 2;
        let (rect, response) = ui.allocate_exact_size(
            egui::Vec2::splat(pixels as f32 / ui.ctx().pixels_per_point()),
            egui::Sense::hover(),
        );
        ui.painter().image(
            self.brand.id(),
            pixel_rect(rect.center(), pixels, ui.ctx().pixels_per_point()),
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Image,
                ui.is_enabled(),
                "MixJam Techno tribal mask",
            )
        });
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_icon_has_its_own_row() {
        let letters = |text: &str| text.replace(' ', "").to_lowercase();
        for (row, icon) in RailIcon::ALL.into_iter().enumerate() {
            assert_eq!(icon as usize, row);
            let name = letters(&format!("{icon:?}"));
            assert!(
                letters(icon.label()).starts_with(&name),
                "{icon:?} has the row of {}",
                icon.label()
            );
            assert!(
                RailIcon::ALL[..row]
                    .iter()
                    .all(|other| other.bytes() != icon.bytes()),
                "{icon:?} has the artwork of another icon"
            );
        }
    }

    #[test]
    fn every_bundled_rail_icon_has_visible_artwork_and_a_transparent_background() {
        let pixels = ICON_PIXELS as u32;
        for icon in RailIcon::ALL {
            assert_eq!(
                image::guess_format(icon.bytes()).unwrap(),
                image::ImageFormat::Png
            );
            let image = image::load_from_memory_with_format(icon.bytes(), image::ImageFormat::Png)
                .unwrap()
                .into_rgba8();
            assert_eq!(image.dimensions(), (pixels, pixels));
            assert!(
                image.pixels().any(|pixel| pixel[3] == 0),
                "{} needs transparency",
                icon.label()
            );
            assert!(
                image.pixels().any(|pixel| pixel[3] > 0),
                "{} has no artwork",
                icon.label()
            );
            assert!(
                image.pixels().any(|pixel| (1..255).contains(&pixel[3])),
                "{} needs antialiased alpha edges",
                icon.label()
            );
        }
        let brand = image::load_from_memory_with_format(BRAND_PNG, image::ImageFormat::Png)
            .unwrap()
            .into_rgba8();
        assert_eq!(brand.dimensions(), (pixels * 2, pixels * 2));
        assert!(brand.pixels().any(|pixel| pixel[3] == 0));
    }

    #[test]
    fn full_tribal_mask_decodes_with_transparent_corners_and_opaque_artwork() {
        let (width, height, raw) = load_tribal_mask_rgba().unwrap();
        assert_eq!((width, height), (1024, 1024));
        assert_eq!(raw.len(), 1024 * 1024 * 4);
        assert_eq!(raw[3], 0);
        let center = (512 * 1024 + 512) * 4;
        assert_eq!(raw[center + 3], 255);
        assert!(
            raw.as_chunks::<4>()
                .0
                .iter()
                .any(|texel| (1..255).contains(&texel[3])),
            "the mask needs antialiased edges"
        );
    }

    #[test]
    fn raster_rects_match_texels_and_snap_to_physical_pixels() {
        for pixels in [ICON_PIXELS, ICON_PIXELS * 2] {
            let rect = pixel_rect(egui::pos2(18.3, 45.7), pixels, 1.0);
            assert!((rect.width() - pixels as f32).abs() < 0.001);
            assert!((rect.height() - pixels as f32).abs() < 0.001);
            for edge in [rect.left(), rect.top(), rect.right(), rect.bottom()] {
                assert!((edge - edge.round()).abs() < 0.001);
            }
        }
    }
}
