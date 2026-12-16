//! Assembling a project from a read header and timeline: each event becomes a
//! clip on its lane, with its sound resolved from the library or the song's
//! own audio.

use super::{
    assets::{encode_float_wave, hex_digest, preserve_wave_with_digest, queue_asset, sha256_bytes},
    layout::{Event, Header, Reference, Timeline, WaveReference},
    waves::{
        EmbeddedRecord, RetainedWave, StemIndex, StretchedCopy, basename, d2_source_wave,
        normalize_saved_path, retain_wave_with_digest, source_wave, stretched_copy,
    },
};
use crate::{
    audio::Pcm,
    compat::{drums, import_support::saved_drive_file, settings},
    engine::{
        Clip, ImportedSample, MAX_TICKS, MissingReference, MissingSample, Project, TICKS_PER_BAR,
        normalize_import,
    },
    library::Library,
    products::Product,
};
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
};

pub(super) fn conflicting_placement_metadata(
    conflicts: &BTreeMap<(u32, u32, u32), usize>,
) -> BTreeMap<String, String> {
    // Clip positions remain in the arrangement. Group repeated trim tuples and
    // split large tables to stay within the per-value metadata limit.
    let header = "Saved span, left trim, right trim (ticks), occurrence count:\n";
    let mut result = BTreeMap::new();
    let mut value = header.to_string();
    let mut part = 1;
    for ((span, left, right), count) in conflicts {
        let row = format!("{span}, {left}, {right}, {count}\n");
        if value.len() + row.len() > 60_000 {
            result.insert(format!("Saved conflicting placements {part}"), value);
            part += 1;
            value = header.to_string();
        }
        value.push_str(&row);
    }
    let key = if part == 1 {
        "Saved conflicting placements".into()
    } else {
        format!("Saved conflicting placements {part}")
    };
    result.insert(key, value);
    result
}

/// The product whose catalog a native ID in a `product` song names. The
/// song's own product comes first. Its loader also reads earlier catalogs:
/// D3 the D2 IDs, D4 the D3 and D2 IDs (D4 songs save drum pads at D3 IDs
/// under their D3 catalog names, tagged `[D3]`), and T2 the D2 kind-2
/// catalog, the contiguous IDs 1..=1957. Do not search other products by ID;
/// equal numbers can identify unrelated sounds.
pub(in crate::compat) fn native_source(
    product: Product,
    native_id: u32,
    library: &Library,
) -> Result<Product, String> {
    if library
        .sample_by_id(product.global_sample_id(native_id)?)
        .is_some()
    {
        return Ok(product);
    }
    Ok(fallback_product(product, native_id))
}

fn fallback_product(product: Product, native_id: u32) -> Product {
    match (product, native_id) {
        (Product::D3 | Product::D4, 1..=12999) | (Product::T2, 1..=1957) => Product::D2,
        (Product::D4, 13000..=18299) => Product::D3,
        _ => product,
    }
}

/// Collect native references before scheduling, including only sounding
/// drum pads. The same product fallback applies as during assembly.
pub(super) fn song_ids(
    bytes: &[u8],
    product: Product,
    header: &Header,
    timeline: &Timeline,
) -> Result<HashSet<u32>, String> {
    let kit = parse_song_kit(&timeline.events, bytes, header, timeline.start, product)?;
    let mut ids = HashSet::new();
    for event in &timeline.events {
        match &event.reference {
            Reference::Native(id) => add_song_source(&mut ids, product, *id),
            Reference::Kit(id) => add_song_source(&mut ids, Product::D2, *id),
            Reference::Wave(wave) => {
                if product == Product::D2 {
                    super::waves::add_packed_source(&mut ids, &wave.path, &timeline.embedded_waves);
                }
                Ok(())
            }
            Reference::Drum(pattern) => add_song_pads(&mut ids, product, kit.as_ref(), pattern),
        }?;
    }
    Ok(ids)
}

/// Only the generated clip survives in a saved song. Its missing-source
/// data still names the sounding pads needed to render it again. Leave
/// malformed data to the normal missing-source diagnostics.
pub(crate) fn add_saved_sources(ids: &mut HashSet<u32>, missing: &[MissingSample]) {
    for sample in missing {
        if let MissingReference::External {
            origin: Some(Product::D2),
            path,
        } = &sample.reference
        {
            super::waves::add_packed_source(ids, &path.to_string_lossy(), &[]);
        }
        if let MissingReference::Generated {
            product,
            kind,
            data,
        } = &sample.reference
            && kind == "native-drum"
            && let Ok((kit, pattern)) = super::assets::saved_drum(data)
        {
            let _ = add_song_pads(ids, *product, Some(&kit), &pattern);
        }
    }
}

fn add_song_pads(
    ids: &mut HashSet<u32>,
    product: Product,
    kit: Option<&drums::Kit>,
    pattern: &drums::Pattern,
) -> Result<(), String> {
    if let Some(kit) = kit {
        for (pad, mask) in kit.pads.iter().zip(&pattern.masks) {
            if *mask != 0 {
                add_song_source(ids, product, pad.native_id)?;
            }
        }
    }
    Ok(())
}

fn add_song_source(ids: &mut HashSet<u32>, product: Product, native: u16) -> Result<(), String> {
    let native = u32::from(native);
    let source = fallback_product(product, native);
    ids.insert(source.global_sample_id(native)?);
    if product != source && crate::catalog::identity(product, native).is_some() {
        ids.insert(product.global_sample_id(native)?);
    }
    Ok(())
}

pub(crate) fn build_project(
    path: &Path,
    bytes: &[u8],
    product: Product,
    library: &Library,
    header: Header,
    timeline: Timeline,
) -> Result<Project, String> {
    let mut assembler = ProjectAssembler::new(path, bytes, product, library, header, timeline)?;
    assembler.assemble()?;
    assembler.finish()
}

struct EventSpanScan {
    inferred_sources: HashMap<String, u32>,
    inconsistent_spans: HashMap<WaveReference, u32>,
    inconsistent_details: HashMap<WaveReference, BTreeMap<(u32, u32, u32), usize>>,
}

struct ResolvedClipSource {
    sample_id: u32,
    frames: u32,
    rate: u32,
    source_bpm: f64,
    declared_ticks: Option<u32>,
}

struct ProjectAssembler<'a> {
    path: &'a Path,
    bytes: &'a [u8],
    product: Product,
    library: &'a Library,
    events: Vec<Event>,
    embedded: Vec<EmbeddedRecord>,
    kit: Option<drums::Kit>,
    prepared_kit: Option<drums::PreparedKit>,
    installed_products: [bool; Product::ALL.len()],
    spans: EventSpanScan,
    project: Project,
    pending_waves: Vec<(PathBuf, Cow<'a, [u8]>)>,
    pending_digests: HashMap<PathBuf, [u8; 32]>,
    pending_bytes: usize,
    drum_cache: HashMap<drums::Pattern, (u32, u32)>,
    // Each generated pattern records the song's hash. Hash the song once.
    mix_hash: Option<String>,
    stem_index: Option<StemIndex>,
    wave_cache: HashMap<WaveReference, (u32, u32, u32)>,
    // Events can name one path with different labels. Each path is resolved,
    // decoded, and hashed once; later references reuse that validated source.
    // The cache holds metadata only. Owned audio belongs to the bounded,
    // content-deduplicated pending assets, including when many paths match it.
    resolved_waves: HashMap<String, Result<RetainedWave, String>>,
    // Saved paths whose missing Time Stretcher copy was rebuilt, with its name.
    stretched_names: HashMap<String, String>,
}

impl<'a> ProjectAssembler<'a> {
    fn new(
        path: &'a Path,
        bytes: &'a [u8],
        product: Product,
        library: &'a Library,
        header: Header,
        timeline: Timeline,
    ) -> Result<Self, String> {
        let events = timeline.events;
        let spans = scan_event_spans(&events);
        let kit = parse_song_kit(&events, bytes, &header, timeline.start, product)?;
        let prepared_kit = prepare_song_kit(kit.as_ref(), &events, library, product);
        let project = initial_project(path, product, library, header, kit.as_ref());
        let installed_products = Product::ALL.map(|entry| library.has_original_provider(entry));
        Ok(Self {
            path,
            bytes,
            product,
            library,
            events,
            embedded: timeline.embedded_waves,
            kit,
            prepared_kit,
            installed_products,
            spans,
            project,
            pending_waves: Vec::new(),
            pending_digests: HashMap::new(),
            pending_bytes: 0,
            drum_cache: HashMap::new(),
            mix_hash: None,
            stem_index: None,
            wave_cache: HashMap::new(),
            resolved_waves: HashMap::new(),
            stretched_names: HashMap::new(),
        })
    }

    fn assemble(&mut self) -> Result<(), String> {
        let events = std::mem::take(&mut self.events);
        for event in events {
            let source = self.resolve_event_source(&event)?;
            let id = self.project.clips.len() as u64 + 1;
            self.project.clips.push(build_clip(id, &event, source)?);
        }
        Ok(())
    }

    fn finish(self) -> Result<Project, String> {
        let project = normalize_import(self.project)?;
        for (path, bytes) in self.pending_waves {
            preserve_wave_with_digest(&path, &bytes, self.pending_digests.get(&path))?;
        }
        Ok(project)
    }

    fn installed_provider(&self, product: Product) -> bool {
        Product::ALL
            .iter()
            .position(|entry| *entry == product)
            .is_some_and(|index| self.installed_products[index])
    }

    fn mix_sha256(&mut self) -> &str {
        let bytes = self.bytes;
        self.mix_hash
            .get_or_insert_with(|| hex_digest(&sha256_bytes(bytes)))
    }

    fn imported_destination_and_mix_meta(&mut self, audio_hash: &str) -> (PathBuf, String, String) {
        let destination = crate::project_io::data_root()
            .join("imported-audio")
            .join(format!("{audio_hash}.wav"));
        let source_mix_name = self
            .path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let source_mix_sha256 = self.mix_sha256().to_owned();
        (destination, source_mix_name, source_mix_sha256)
    }

    fn queue_provenance_json(
        &mut self,
        destination: &Path,
        provenance: &serde_json::Value,
    ) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(provenance).map_err(|error| error.to_string())?;
        let digest = sha256_bytes(&bytes);
        let path = destination.with_extension(format!("{}.json", hex_digest(&digest)));
        queue_asset(
            &mut self.pending_waves,
            &mut self.pending_bytes,
            path.clone(),
            bytes,
        )?;
        self.pending_digests.insert(path, digest);
        Ok(())
    }

    fn resolve_event_source(&mut self, event: &Event) -> Result<ResolvedClipSource, String> {
        let inferred_ticks = source_key(&event.reference)
            .and_then(|key| self.spans.inferred_sources.get(&key).copied())
            .unwrap_or(TICKS_PER_BAR);
        match &event.reference {
            Reference::Native(id) => {
                self.resolve_native_source(u32::from(*id), false, inferred_ticks)
            }
            Reference::Kit(id) => self.resolve_native_source(u32::from(*id), true, inferred_ticks),
            Reference::Wave(wave_ref) => self.resolve_wave_source(event, wave_ref, inferred_ticks),
            Reference::Drum(pattern) => self.resolve_drum_source(pattern.clone()),
        }
    }

    fn resolve_native_source(
        &mut self,
        native_id: u32,
        is_kit: bool,
        inferred_ticks: u32,
    ) -> Result<ResolvedClipSource, String> {
        let source_product = if is_kit {
            Product::D2
        } else {
            native_source(self.product, native_id, self.library)?
        };
        let id = source_product.global_sample_id(native_id)?;
        if let Some(sample) = self.library.sample_by_id(id) {
            return Ok(ResolvedClipSource {
                sample_id: id,
                frames: sample.frame_count,
                rate: sample.sample_rate,
                source_bpm: sample.source_bpm,
                declared_ticks: Some(
                    sample
                        .bars
                        .checked_mul(TICKS_PER_BAR)
                        .ok_or("The native sample span exceeds the timeline.")?,
                ),
            });
        }
        self.record_missing_native(source_product, native_id, id, inferred_ticks)
    }

    fn record_missing_native(
        &mut self,
        source_product: Product,
        native_id: u32,
        id: u32,
        inferred_ticks: u32,
    ) -> Result<ResolvedClipSource, String> {
        let metadata = crate::catalog::identity(source_product, native_id);
        let ticks = metadata.map_or(inferred_ticks, |entry| {
            entry.bars.saturating_mul(TICKS_PER_BAR)
        });
        let bpm = metadata.map_or(self.project.bpm, |entry| entry.source_bpm);
        if self.project.missing_sample(id).is_none() {
            let reason = self.library.describe_missing_with(
                source_product,
                native_id,
                self.installed_provider(source_product),
            );
            let name = metadata.map_or_else(
                || format!("{} sample {native_id}", source_product.label()),
                |entry| entry.display_name(source_product),
            );
            let mut missing = MissingSample::native(
                source_product,
                native_id,
                name,
                bpm,
                ticks,
                metadata.is_none(),
                reason,
            )?;
            populate_native_missing_metadata(&mut missing, metadata);
            self.project.missing_samples.push(missing);
        }
        Ok(ResolvedClipSource {
            sample_id: id,
            frames: metadata.map_or(0, |entry| entry.frame_count),
            rate: legacy_format::NATIVE_SAMPLE_RATE,
            source_bpm: bpm,
            declared_ticks: Some(ticks),
        })
    }

    fn resolve_wave_source(
        &mut self,
        event: &Event,
        wave_ref: &WaveReference,
        inferred_ticks: u32,
    ) -> Result<ResolvedClipSource, String> {
        let key = WaveReference {
            path: normalize_saved_path(&wave_ref.path),
            declared_ticks: wave_ref.declared_ticks,
            metadata: wave_ref.metadata.clone(),
        };
        let (id, frames, sample_rate) = match self.wave_cache.get(&key).copied() {
            Some(cached) => cached,
            None => self.resolve_and_cache_wave(&key, wave_ref, inferred_ticks)?,
        };
        let span = self.wave_clip_span(id, event, wave_ref.declared_ticks);
        Ok(ResolvedClipSource {
            sample_id: id,
            frames,
            rate: sample_rate,
            source_bpm: self.project.bpm,
            declared_ticks: span,
        })
    }

    fn resolve_and_cache_wave(
        &mut self,
        key: &WaveReference,
        wave_ref: &WaveReference,
        inferred_ticks: u32,
    ) -> Result<(u32, u32, u32), String> {
        let has_embedded = self
            .embedded
            .iter()
            .any(|source| normalize_saved_path(&source.path) == key.path);
        let resolved = self.resolve_cached_wave(key, wave_ref, has_embedded)?;
        let candidates = self.wave_candidates(&wave_ref.path, has_embedded);
        match resolved {
            Ok(wave) => self.register_retained_wave(key, wave_ref, wave, candidates),
            Err(error) if has_embedded => Err(error),
            Err(reason) => self.register_missing_wave(key, wave_ref, inferred_ticks, reason),
        }
    }

    fn resolve_cached_wave(
        &mut self,
        key: &WaveReference,
        wave_ref: &WaveReference,
        has_embedded: bool,
    ) -> Result<Result<RetainedWave, String>, String> {
        if let Some(resolved) = self.resolved_waves.get(&key.path) {
            return Ok(resolved.clone());
        }
        let resolved = self.load_wave_for_path(key, wave_ref, has_embedded)?;
        self.resolved_waves
            .insert(key.path.clone(), resolved.clone());
        Ok(resolved)
    }

    fn load_wave_for_path(
        &mut self,
        key: &WaveReference,
        wave_ref: &WaveReference,
        has_embedded: bool,
    ) -> Result<Result<RetainedWave, String>, String> {
        let initial = self.read_initial_wave(&wave_ref.path);
        let mut known_digest = None;
        let wave = match initial {
            Err(reason) if self.product == Product::T2 && !has_embedded => {
                match self.try_stretched_fallback(key, wave_ref, &mut known_digest)? {
                    Some(wave) => Ok(wave),
                    None => Err(reason),
                }
            }
            other => other,
        };
        self.retain_resolved_wave(wave, known_digest)
    }

    fn read_initial_wave(&self, source_path: &str) -> Result<super::waves::Wave<'a>, String> {
        if self.product == Product::D2 {
            d2_source_wave(source_path, self.bytes, &self.embedded, self.library)
        } else {
            source_wave(source_path, self.bytes, &self.embedded, self.library)
        }
    }

    fn retain_resolved_wave(
        &mut self,
        wave: Result<super::waves::Wave<'a>, String>,
        known_digest: Option<[u8; 32]>,
    ) -> Result<Result<RetainedWave, String>, String> {
        let Ok(wave) = wave else {
            return Ok(Err(wave.err().expect("err branch")));
        };
        let (retained, digest) = retain_wave_with_digest(
            wave,
            &mut self.pending_waves,
            &mut self.pending_bytes,
            known_digest,
        )?;
        self.pending_digests.insert(retained.path.clone(), digest);
        Ok(Ok(retained))
    }

    fn try_stretched_fallback(
        &mut self,
        key: &WaveReference,
        wave_ref: &WaveReference,
        known_digest: &mut Option<[u8; 32]>,
    ) -> Result<Option<super::waves::Wave<'static>>, String> {
        let Some(copy) = stretched_copy(
            &wave_ref.metadata,
            self.library,
            &mut self.stem_index,
            self.project.bpm,
            wave_ref.declared_ticks,
        )?
        else {
            return Ok(None);
        };
        let StretchedCopy {
            wave,
            digest,
            name,
            original,
            target_bpm,
        } = copy;
        let audio_hash = hex_digest(&digest);
        let (destination, source_mix_name, source_mix_sha256) =
            self.imported_destination_and_mix_meta(&audio_hash);
        let provenance = serde_json::json!({
            "schema_version": 1, "product": self.product,
            "source_mix_name": source_mix_name,
            "source_mix_sha256": source_mix_sha256,
            "saved_path": &wave_ref.path,
            "saved_labels": [
                wave_ref.metadata.get("Native label 1"),
                wave_ref.metadata.get("Native label 2"),
            ],
            "original": original,
            "target_bpm": target_bpm,
            "stretcher": "sample_edit::time_stretch",
            "rendered_audio_sha256": audio_hash,
        });
        self.queue_provenance_json(&destination, &provenance)?;
        *known_digest = Some(digest);
        self.stretched_names.insert(key.path.clone(), name);
        Ok(Some(wave))
    }

    fn wave_candidates(&self, source_path: &str, has_embedded: bool) -> Vec<PathBuf> {
        if has_embedded
            || source_path.to_lowercase().ends_with(".pxd")
            || saved_drive_file(source_path).is_some()
        {
            return Vec::new();
        }
        self.library
            .find_wav_candidates(source_path)
            .unwrap_or_default()
    }

    fn register_retained_wave(
        &mut self,
        key: &WaveReference,
        wave_ref: &WaveReference,
        wave: RetainedWave,
        candidates: Vec<PathBuf>,
    ) -> Result<(u32, u32, u32), String> {
        let destination = wave.path;
        let reusable = candidates.len() < 2;
        let id = if let Some(existing) = reusable
            .then(|| self.find_reusable_imported_sample(&destination))
            .flatten()
        {
            existing
        } else {
            let id = self.project.next_import_id()?;
            let name = self
                .stretched_names
                .get(&key.path)
                .cloned()
                .unwrap_or_else(|| basename(&wave_ref.path).into());
            self.project.imported_samples.push(ImportedSample {
                id,
                name,
                group_name: "Imported".into(),
                path: destination,
                source_bpm: self.project.bpm,
                source_sample_rate: Some(wave.sample_rate),
                origin: Some(self.product),
            });
            id
        };
        crate::library::record_wav_conflict(&mut self.project, &wave_ref.path, id, candidates);
        let value = (id, wave.frames, wave.sample_rate);
        self.wave_cache.insert(key.clone(), value);
        Ok(value)
    }

    fn find_reusable_imported_sample(&self, destination: &Path) -> Option<u32> {
        self.project
            .imported_samples
            .iter()
            .find(|sample| sample.path == destination && !self.sample_in_conflicts(sample.id))
            .map(|sample| sample.id)
    }

    fn sample_in_conflicts(&self, sample_id: u32) -> bool {
        self.project
            .sample_conflicts
            .iter()
            .any(|conflict| conflict.sample_ids.contains(&sample_id))
    }

    fn register_missing_wave(
        &mut self,
        key: &WaveReference,
        wave_ref: &WaveReference,
        inferred_ticks: u32,
        reason: String,
    ) -> Result<(u32, u32, u32), String> {
        let id = self.project.next_import_id()?;
        let named = joined_native_labels(&wave_ref.metadata);
        let imported = ImportedSample {
            id,
            name: if named.is_empty() {
                basename(&wave_ref.path).into()
            } else {
                named
            },
            group_name: "Imported".into(),
            path: PathBuf::from(&wave_ref.path),
            source_bpm: self.project.bpm,
            source_sample_rate: None,
            origin: Some(self.product),
        };
        let inconsistent = self.spans.inconsistent_spans.get(key).copied();
        let nominal_ticks = inconsistent
            .or(wave_ref.declared_ticks)
            .unwrap_or(inferred_ticks);
        let mut missing = MissingSample::external(&imported, nominal_ticks, reason);
        missing.length_inferred = wave_ref.declared_ticks.is_none() || inconsistent.is_some();
        if inconsistent.is_some() {
            missing.metadata.insert(
                "Length confidence".into(),
                "Saved trims exceed a saved source span. The minimum \
                 compatible whole-bar source length is inferred; valid saved \
                 placement spans are retained."
                    .into(),
            );
            missing.metadata.extend(conflicting_placement_metadata(
                &self.spans.inconsistent_details[key],
            ));
        }
        missing.metadata.insert(
            "Sample rate basis".into(),
            "Temporary trim reference; original file rate is unavailable.".into(),
        );
        missing.metadata.extend(wave_ref.metadata.clone());
        self.project.missing_samples.push(missing);
        let cached = (id, 0, legacy_format::NATIVE_SAMPLE_RATE);
        self.wave_cache.insert(key.clone(), cached);
        Ok(cached)
    }

    fn wave_clip_span(&self, id: u32, event: &Event, declared_ticks: Option<u32>) -> Option<u32> {
        let Some(missing) = self.project.missing_sample(id) else {
            return declared_ticks;
        };
        let invalid_declared = declared_ticks
            .is_none_or(|ticks| event.left_trim.saturating_add(event.right_trim) >= ticks);
        if invalid_declared {
            Some(missing.nominal_ticks)
        } else {
            declared_ticks
        }
    }

    fn resolve_drum_source(
        &mut self,
        pattern: drums::Pattern,
    ) -> Result<ResolvedClipSource, String> {
        let (id, frames) = match self.drum_cache.get(&pattern).copied() {
            Some(cached) => cached,
            None => self.build_and_cache_drum(pattern)?,
        };
        Ok(ResolvedClipSource {
            sample_id: id,
            frames,
            rate: legacy_format::NATIVE_SAMPLE_RATE,
            source_bpm: self.project.bpm,
            declared_ticks: Some(TICKS_PER_BAR),
        })
    }

    fn build_and_cache_drum(&mut self, pattern: drums::Pattern) -> Result<(u32, u32), String> {
        let source_kit = self.kit.as_ref().ok_or("The native drum kit is missing.")?;
        let name = drum_pattern_name(&pattern);
        let rendered = self.render_drum_pattern(source_kit, &pattern);
        let result = match rendered {
            Err(reason) => self.register_missing_drum(name, pattern.clone(), reason)?,
            Ok(pcm) => self.register_rendered_drum(name, &pattern, pcm)?,
        };
        self.drum_cache.insert(pattern, result);
        Ok(result)
    }

    fn render_drum_pattern(
        &self,
        source_kit: &drums::Kit,
        pattern: &drums::Pattern,
    ) -> Result<Pcm, String> {
        match self.prepared_kit.as_ref() {
            Some(prepared) => drums::render(prepared, pattern, self.project.bpm),
            None => drums::prepare_kit(
                source_kit,
                self.library,
                self.product,
                std::iter::once(pattern),
            )
            .and_then(|prepared| drums::render(&prepared, pattern, self.project.bpm)),
        }
    }

    fn register_missing_drum(
        &mut self,
        name: String,
        pattern: drums::Pattern,
        reason: String,
    ) -> Result<(u32, u32), String> {
        let id = self.project.next_import_id()?;
        let native_id = pattern.native_id.to_string();
        let data = serde_json::json!({
            "kit": self.kit.as_ref(),
            "pattern": pattern,
        });
        self.project.missing_samples.push(MissingSample {
            id,
            name,
            source_bpm: self.project.bpm,
            sample_rate: legacy_format::NATIVE_SAMPLE_RATE,
            nominal_ticks: TICKS_PER_BAR,
            length_inferred: false,
            reference: MissingReference::Generated {
                product: self.product,
                kind: "native-drum".into(),
                data,
            },
            reason,
            metadata: BTreeMap::from([("Native pattern ID".into(), native_id)]),
        });
        Ok((id, 0))
    }

    fn register_rendered_drum(
        &mut self,
        name: String,
        pattern: &drums::Pattern,
        pcm: Pcm,
    ) -> Result<(u32, u32), String> {
        let wave = encode_float_wave(&pcm)?;
        let wave_digest = sha256_bytes(&wave);
        let hash = hex_digest(&wave_digest);
        let (destination, source_mix_name, source_mix_sha256) =
            self.imported_destination_and_mix_meta(&hash);
        let id = self.ensure_drum_imported_sample(name, &destination, wave, wave_digest)?;
        let provenance = serde_json::json!({
            "schema_version": 1, "product": self.product,
            "source_mix_name": source_mix_name,
            "source_mix_sha256": source_mix_sha256,
            "source_bpm": self.project.bpm, "native_units_per_bar": 128,
            "pattern": pattern, "kit": &self.kit,
            "rendered_audio_sha256": hash, "renderer_policy": drums::renderer_policy(self.product),
        });
        self.queue_provenance_json(&destination, &provenance)?;
        let frames =
            u32::try_from(pcm.frames()).map_err(|_| "The generated drum pattern is too long.")?;
        Ok((id, frames))
    }

    fn ensure_drum_imported_sample(
        &mut self,
        name: String,
        destination: &Path,
        wave: Vec<u8>,
        wave_digest: [u8; 32],
    ) -> Result<u32, String> {
        if let Some(existing) = self
            .project
            .imported_samples
            .iter()
            .find(|sample| sample.path == destination)
        {
            return Ok(existing.id);
        }
        let id = self.project.next_import_id()?;
        self.project.imported_samples.push(ImportedSample {
            id,
            name,
            group_name: "Groove".into(),
            path: destination.to_path_buf(),
            source_bpm: self.project.bpm,
            source_sample_rate: Some(legacy_format::NATIVE_SAMPLE_RATE),
            origin: Some(self.product),
        });
        queue_asset(
            &mut self.pending_waves,
            &mut self.pending_bytes,
            destination.to_path_buf(),
            wave,
        )?;
        self.pending_digests
            .insert(destination.to_path_buf(), wave_digest);
        Ok(id)
    }
}

fn source_key(reference: &Reference) -> Option<String> {
    match reference {
        Reference::Native(id) => Some(format!("native:{id}")),
        Reference::Kit(id) => Some(format!("kit:{id}")),
        Reference::Wave(source) => Some(format!("external:{}", normalize_saved_path(&source.path))),
        Reference::Drum(_) => None,
    }
}

fn track_positions(events: &[Event]) -> HashMap<usize, Vec<u32>> {
    let mut positions: HashMap<usize, Vec<u32>> = HashMap::new();
    for event in events {
        positions
            .entry(event.track)
            .or_default()
            .push(event.position);
    }
    for starts in positions.values_mut() {
        starts.sort_unstable();
        starts.dedup();
    }
    positions
}

fn inferred_event_span(event: &Event, starts: &[u32]) -> u32 {
    let next = starts.partition_point(|start| *start <= event.position);
    let guess = starts
        .get(next)
        .map_or(TICKS_PER_BAR, |start| start - event.position)
        .max(TICKS_PER_BAR);
    guess
        .saturating_add(event.left_trim)
        .saturating_add(event.right_trim)
        .min(MAX_TICKS)
}

fn record_inconsistent_wave(event: &Event, source: &WaveReference, scan: &mut EventSpanScan) {
    let Some(declared) = source.declared_ticks else {
        return;
    };
    let trims = event.left_trim.saturating_add(event.right_trim);
    if trims < declared {
        return;
    }
    let minimum = trims
        .saturating_add(1)
        .div_ceil(TICKS_PER_BAR)
        .saturating_mul(TICKS_PER_BAR)
        .min(MAX_TICKS);
    let mut key = source.clone();
    key.path = normalize_saved_path(&key.path);
    *scan
        .inconsistent_details
        .entry(key.clone())
        .or_default()
        .entry((declared, event.left_trim, event.right_trim))
        .or_default() += 1;
    scan.inconsistent_spans
        .entry(key)
        .and_modify(|span| *span = (*span).max(minimum))
        .or_insert(minimum);
}

fn scan_event_spans(events: &[Event]) -> EventSpanScan {
    let positions = track_positions(events);
    let mut scan = EventSpanScan {
        inferred_sources: HashMap::new(),
        inconsistent_spans: HashMap::new(),
        inconsistent_details: HashMap::new(),
    };
    for event in events {
        let span = inferred_event_span(event, &positions[&event.track]);
        if let Some(key) = source_key(&event.reference) {
            scan.inferred_sources
                .entry(key)
                .and_modify(|value| *value = (*value).max(span))
                .or_insert(span);
        }
        if let Reference::Wave(source) = &event.reference {
            record_inconsistent_wave(event, source, &mut scan);
        }
    }
    scan
}

fn parse_song_kit(
    events: &[Event],
    bytes: &[u8],
    header: &Header,
    timeline_start: usize,
    product: Product,
) -> Result<Option<drums::Kit>, String> {
    if !events
        .iter()
        .any(|event| matches!(event.reference, Reference::Drum(_)))
    {
        return Ok(None);
    }
    Ok(Some(drums::parse_kit(
        bytes,
        header.after_mixer,
        timeline_start,
        product,
    )?))
}

fn prepare_song_kit(
    kit: Option<&drums::Kit>,
    events: &[Event],
    library: &Library,
    product: Product,
) -> Option<drums::PreparedKit> {
    let source_kit = kit?;
    drums::prepare_kit(
        source_kit,
        library,
        product,
        events.iter().filter_map(|event| match &event.reference {
            Reference::Drum(pattern) => Some(pattern),
            _ => None,
        }),
    )
    .ok()
}

fn initial_project(
    path: &Path,
    product: Product,
    library: &Library,
    header: Header,
    kit: Option<&drums::Kit>,
) -> Project {
    let (master, unusable) = settings::booster(product, &header.settings);
    let mut source_notices = header.source_notices;
    source_notices.extend(settings::notices(
        product,
        &header.settings,
        kit.is_some(),
        &unusable,
    ));
    source_notices.extend(kit.and_then(drums::effects_notice));
    Project {
        title: if header.title.is_empty() {
            path.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into()
        } else {
            header.title
        },
        author: header.author,
        bpm: header.bpm,
        pitch_ratio: header.effective_bpm / header.bpm,
        master_gain: 1.0,
        tracks: header.tracks,
        source_notices,
        source_settings: header.settings.entries,
        libraries: library.bindings().to_vec(),
        master,
        ..Project::default()
    }
}

fn populate_native_missing_metadata(
    missing: &mut MissingSample,
    metadata: Option<&crate::catalog::WaveMetadata>,
) {
    if let Some(entry) = metadata {
        missing.metadata.insert("Code".into(), entry.code.clone());
        missing
            .metadata
            .insert("Group".into(), entry.group_name.clone());
        missing
            .metadata
            .insert("Catalog frames".into(), entry.frame_count.to_string());
    } else {
        missing.metadata.insert(
            "Length inference".into(),
            "Next placement on the track, with a one-bar minimum.".into(),
        );
    }
}

fn joined_native_labels(metadata: &BTreeMap<String, String>) -> String {
    [
        metadata.get("Native label 1"),
        metadata.get("Native label 2"),
    ]
    .into_iter()
    .flatten()
    .map(String::as_str)
    .filter(|text| !text.is_empty())
    .collect::<Vec<_>>()
    .join(" ")
}

fn drum_pattern_name(pattern: &drums::Pattern) -> String {
    let label = format!("{} {}", pattern.group, pattern.variant)
        .trim()
        .to_string();
    if label.is_empty() {
        format!("Drum pattern {}", pattern.native_id)
    } else {
        label
    }
}

fn clip_length_ticks(event: &Event, source: &ResolvedClipSource) -> Result<u32, String> {
    let measured_ticks = (f64::from(source.frames) * source.source_bpm * f64::from(TICKS_PER_BAR)
        / (f64::from(source.rate) * 240.0))
        .round();
    // Native catalogs keep a whole-bar tile span even when PCM ends sooner.
    let full_ticks = source.declared_ticks.map_or(measured_ticks, f64::from);
    if !full_ticks.is_finite() || !(1.0..=f64::from(MAX_TICKS)).contains(&full_ticks) {
        return Err("The native sample duration exceeds the timeline.".into());
    }
    (full_ticks as u32)
        .checked_sub(event.left_trim)
        .and_then(|length| length.checked_sub(event.right_trim))
        .filter(|length| *length > 0)
        .ok_or_else(|| "The native clip has invalid trim data.".into())
}

fn clip_offset_frames(event: &Event, source: &ResolvedClipSource) -> Result<u32, String> {
    let offset_frames = (f64::from(event.left_trim) * f64::from(source.rate) * 240.0
        / (source.source_bpm * f64::from(TICKS_PER_BAR)))
    .round();
    if !offset_frames.is_finite()
        || offset_frames > f64::from(u32::MAX)
        || (source.declared_ticks.is_none() && offset_frames > f64::from(source.frames))
    {
        return Err("The native clip trim exceeds its source audio.".into());
    }
    Ok(offset_frames as u32)
}

fn build_clip(id: u64, event: &Event, source: ResolvedClipSource) -> Result<Clip, String> {
    let length_ticks = clip_length_ticks(event, &source)?;
    let offset_frames = clip_offset_frames(event, &source)?;
    Ok(Clip {
        id,
        sample_id: source.sample_id,
        track: event.track,
        start_tick: event.position,
        length_ticks,
        offset_frames,
        gain: event.gain,
        fades: Default::default(),
        pitch_cents: 0,
        reverse: false,
    })
}
