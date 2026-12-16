//! Projection shared by the D1 and T1 grids. The profile readers own
//! footer validation, audio admission, kit matching and clock conversion.
use super::import_support::{inferred_lengths, rejected_reference};
use crate::{
    catalog::WaveMetadata,
    engine::{Clip, ImportedSample, MissingReference, MissingSample, Project, TICKS_PER_BAR},
    products::Product,
};
use legacy_format::mix::TRACKS;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

pub(super) fn file_title(path: &Path) -> String {
    path.file_stem().map_or_else(
        || "Untitled".into(),
        |name| name.to_string_lossy().into_owned(),
    )
}

pub(super) struct Grid {
    pub project: Project,
    /// Native identifier to project identifier and nominal bar count.
    sources: HashMap<u16, (u32, u32)>,
    product: Product,
    lengths: HashMap<u16, u32>,
}

pub(super) struct Wave {
    pub path: PathBuf,
    pub bars: u32,
    pub rate: u32,
    pub candidates: Vec<PathBuf>,
}

/// The original strings survive even when a reference cannot be opened.
pub(super) struct Import {
    pub source_id: u16,
    pub labels: [String; 2],
    pub raw_path: String,
    pub category: String,
    pub name: String,
    pub group: String,
}

pub(super) struct Kit {
    pub first: u16,
    pub last: u16,
    pub name: String,
    pub matched: bool,
}

impl Grid {
    pub fn new(
        product: Product,
        bpm: f64,
        title: String,
        routes: [u16; TRACKS],
        events: impl Iterator<Item = (usize, usize, u16)>,
    ) -> Self {
        let mut project = Project {
            title,
            bpm,
            master_gain: 1.0,
            ..Project::default()
        };
        for (track, route) in project.tracks.iter_mut().zip(routes) {
            track.left_enabled = matches!(route, 0 | 1);
            track.right_enabled = matches!(route, 0 | 2);
        }
        Self {
            project,
            sources: HashMap::new(),
            product,
            lengths: inferred_lengths(events),
        }
    }

    /// Allocate IDs in footer order, before resolving any native sample.
    pub fn import(
        &mut self,
        record: Import,
        saved: Result<PathBuf, String>,
        read: impl FnOnce(&Path, &str) -> Result<Wave, String>,
    ) -> Result<(), String> {
        let rejected = saved.is_err();
        let (saved_path, result) = match saved {
            Ok(path) => {
                let result = read(&path, &record.raw_path);
                (path, result)
            }
            Err(reason) => (PathBuf::from(&record.raw_path), Err(reason)),
        };
        let id = self.project.next_import_id()?;
        let source = ImportedSample {
            id,
            name: record.name,
            group_name: record.group,
            path: saved_path,
            source_bpm: self.project.bpm,
            source_sample_rate: None,
            origin: Some(self.product),
        };
        let bars = match result {
            Ok(wave) => {
                crate::library::record_wav_conflict(
                    &mut self.project,
                    &record.raw_path,
                    id,
                    wave.candidates,
                );
                self.project.imported_samples.push(ImportedSample {
                    path: wave.path,
                    source_sample_rate: Some(wave.rate),
                    ..source
                });
                wave.bars
            }
            Err(reason) => {
                let bars = self.inferred_bars(record.source_id);
                let mut missing = MissingSample::external(&source, bars * TICKS_PER_BAR, reason);
                if rejected {
                    missing.reference =
                        rejected_reference(self.product, &record.raw_path, record.source_id);
                }
                let [first, second] = record.labels;
                for (key, value) in [
                    ("source_id", record.source_id.to_string()),
                    ("label_1", first),
                    ("label_2", second),
                    ("saved_path", record.raw_path),
                    ("category", record.category),
                ] {
                    missing.metadata.insert(key.into(), value);
                }
                self.project.missing_samples.push(missing);
                bars
            }
        };
        self.sources.insert(record.source_id, (id, bars));
        Ok(())
    }

    pub fn needs_import(&self, source_id: u16, library: &crate::library::Library) -> bool {
        !library.is_song_lookup() || self.lengths.contains_key(&source_id)
    }

    fn inferred_bars(&self, native: u16) -> u32 {
        self.lengths.get(&native).copied().unwrap_or(1)
    }

    /// Keep the first occurrence order, skipping footer imports and repeats.
    pub fn resolve_remaining(
        &mut self,
        ids: impl Iterator<Item = u16>,
        mut resolve: impl FnMut(&mut Self, u16) -> Result<(u32, u32), String>,
    ) -> Result<(), String> {
        for id in ids {
            if !self.sources.contains_key(&id) {
                let source = resolve(self, id)?;
                self.sources.insert(id, source);
            }
        }
        Ok(())
    }

    pub fn bars(&self, native: u16) -> Option<u32> {
        self.sources.get(&native).map(|(_, bars)| *bars)
    }

    pub fn sample_id(&self, native: u16) -> Option<u32> {
        self.sources.get(&native).map(|(id, _)| *id)
    }

    /// A remapped kit must not take the catalog identity of another kit.
    pub fn unresolved_kit(&mut self, native: u16, kit: Kit) -> Result<(u32, u32, String), String> {
        let reason = format!(
            "The saved {} expansion kit name or ID range cannot be matched to the active catalog.",
            self.product.label()
        );
        self.placeholder(native, reason, None, Some(kit))
    }

    pub fn placeholder(
        &mut self,
        native: u16,
        reason: String,
        metadata: Option<&WaveMetadata>,
        kit: Option<Kit>,
    ) -> Result<(u32, u32, String), String> {
        let (bars, name) = match metadata {
            Some(sample) => (sample.bars, sample.display_name(self.product)),
            None => (
                self.inferred_bars(native),
                format!("{} sample {native}", self.product.label()),
            ),
        };
        let nominal_ticks = bars
            .checked_mul(TICKS_PER_BAR)
            .ok_or("The sample bar length is too large.")?;
        let mut missing = MissingSample::native(
            self.product,
            u32::from(native),
            name,
            self.project.bpm,
            nominal_ticks,
            metadata.is_none(),
            reason,
        )?;
        let code = metadata.map_or_else(String::new, |sample| {
            insert_catalog_metadata(&mut missing, sample)
        });
        if let Some(kit) = kit {
            self.record_kit(native, kit, &mut missing)?;
        }
        let id = missing.id;
        self.project.missing_samples.push(missing);
        Ok((id, bars, code))
    }

    fn record_kit(&self, native: u16, kit: Kit, missing: &mut MissingSample) -> Result<(), String> {
        if !kit.matched {
            missing.id = self.project.next_import_id()?;
            missing.reference = MissingReference::Generated {
                product: self.product,
                kind: "unresolved-kit".into(),
                data: serde_json::json!({
                    "native_id": native, "first_id": kit.first,
                    "last_id": kit.last, "name": kit.name
                }),
            };
        }
        for (key, value) in [
            ("kit_name", kit.name),
            ("source_id", native.to_string()),
            ("kit_first_id", kit.first.to_string()),
            ("kit_last_id", kit.last.to_string()),
        ] {
            missing.metadata.insert(key.into(), value);
        }
        Ok(())
    }

    pub fn add_clip(&mut self, sample_id: u32, track: usize, start_tick: u32, length_ticks: u32) {
        self.project.clips.push(Clip {
            id: self.project.clips.len() as u64 + 1,
            sample_id,
            track,
            start_tick,
            length_ticks,
            offset_frames: 0,
            gain: 1.0,
            fades: Default::default(),
            pitch_cents: 0,
            reverse: false,
        });
    }
}

fn insert_catalog_metadata(
    missing: &mut MissingSample,
    sample: &crate::catalog::WaveMetadata,
) -> String {
    for (key, value) in [
        ("code", sample.code.clone()),
        ("category", sample.group_name.clone()),
        ("catalog_bars", sample.bars.to_string()),
        ("catalog_frame_count", sample.frame_count.to_string()),
    ] {
        missing.metadata.insert(key.into(), value);
    }
    if let Some(digest) = &sample.pcm_digest {
        missing.metadata.insert("pcm_digest".into(), digest.clone());
    }
    sample.code.clone()
}
