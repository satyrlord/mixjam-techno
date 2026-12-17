//! Plan the native IDs of an indexed WAV folder without changing the library.
//! RootIndex stores each path once, so file indices also identify distinct paths.

use super::{AudioSource, Library, LibraryBinding, Product, RootIndex, Sample, comparable_digest};
use crate::catalog::WaveMetadata;
use crate::library::naming::{
    canonical_group, compact_name, in_foreign_product_folder, product_folder_hint,
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

type PcmIdentity = ([u8; 16], u32);

#[derive(Clone, Copy)]
struct Identity<'a> {
    id: u32,
    entry: &'a WaveMetadata,
    digest: Option<[u8; 16]>,
}

impl<'a> Identity<'a> {
    fn checked(
        product: Product,
        entry: &'a WaveMetadata,
        seen: &mut HashSet<u32>,
    ) -> Result<Self, String> {
        let id = product.global_sample_id(entry.native_id)?;
        if !seen.insert(id)
            || entry.bars == 0
            || entry.frame_count == 0
            || !entry.source_bpm.is_finite()
            || entry.source_bpm <= 0.0
        {
            return Err("The bundled sample identity has invalid or duplicate metadata.".into());
        }
        let digest = entry.pcm_identity().filter(|_| entry.frame_count > 2);
        Ok(Self { id, entry, digest })
    }

    fn key(self) -> Option<PcmIdentity> {
        self.digest.map(|digest| (digest, self.entry.frame_count))
    }

    fn adopt(self, file: &Sample) -> Sample {
        // Keep the file's display name, path and measured audio data.
        Sample {
            id: self.id,
            code: self.entry.code.clone(),
            group_name: self.entry.group_name.clone(),
            bars: self.entry.bars,
            source_bpm: self.entry.source_bpm,
            ..file.clone()
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Evidence {
    Label,
    Code,
}

/// A candidate wins only if no other candidate has the same best evidence.
/// Seeing the same ID or file again through an alias does not create a tie.
#[derive(Default)]
struct Choice<T> {
    best: Option<(Evidence, T)>,
    tied: bool,
}

impl<T: Copy + Eq> Choice<T> {
    fn offer(&mut self, evidence: Evidence, candidate: T) {
        match self.best {
            Some((best, _)) if evidence < best => {}
            Some((best, previous)) if evidence == best => self.tied |= previous != candidate,
            _ => {
                self.best = Some((evidence, candidate));
                self.tied = false;
            }
        }
    }

    fn winner(&self) -> Option<(Evidence, T)> {
        self.best.filter(|_| !self.tied)
    }
}

#[derive(Default)]
pub(super) struct Registration<'a> {
    matches: Vec<(Identity<'a>, usize)>,
    verified: HashSet<u32>,
    unverified: HashMap<u32, usize>,
    duplicates: Vec<usize>,
    binding: Option<LibraryBinding>,
}

impl<'a> Registration<'a> {
    pub(super) fn plan<'m>(
        library: &Library,
        product: Product,
        index: &RootIndex,
        metadata: &'a [WaveMetadata],
        supplement: bool,
        aliases: impl Fn(u32) -> &'m [WaveMetadata],
    ) -> Result<Self, String> {
        let mut plan = Self::default();
        let mut seen = HashSet::new();
        let mut exact: HashMap<PcmIdentity, Vec<Identity<'a>>> = HashMap::new();
        let mut fallback = Vec::new();
        for entry in metadata {
            let identity = Identity::checked(product, entry, &mut seen)?;
            if supplement && library.by_id.contains_key(&identity.id) {
                plan.record_copies(library, index, identity);
            } else if let Some(key) = identity
                .key()
                .filter(|key| index.by_digest.contains_key(key))
            {
                exact.entry(key).or_default().push(identity);
            } else {
                fallback.push(identity);
            }
        }

        let folder = Folder {
            samples: &library.samples,
            index,
            product,
        };
        for (key, mut identities) in exact {
            plan.assign_audio(&folder, &mut identities, index.by_digest[&key].clone());
        }
        plan.assign_names(&folder, fallback, aliases);
        plan.finish(library, &folder, supplement)
    }

    fn finish(
        mut self,
        library: &Library,
        folder: &Folder<'_>,
        supplement: bool,
    ) -> Result<Self, String> {
        if self
            .matches
            .iter()
            .any(|(identity, _)| library.by_id.contains_key(&identity.id))
        {
            return Err("The WAV folder contains a conflicting sample identity.".into());
        }
        // Hash map iteration order must not affect the palette.
        self.matches.sort_by_key(|(identity, _)| identity.id);
        if !supplement && !self.matches.is_empty() {
            self.binding = Some(LibraryBinding {
                product: folder.product,
                root: folder.index.root.clone(),
            });
        }
        Ok(self)
    }

    fn record_copies(&mut self, library: &Library, index: &RootIndex, identity: Identity<'_>) {
        if library.verified.contains(&identity.id)
            && let Some(key) = identity.key()
            && let Some(files) = index.by_digest.get(&key)
        {
            self.duplicates.extend_from_slice(files);
        }
    }

    fn assign_audio(
        &mut self,
        folder: &Folder<'_>,
        identities: &mut [Identity<'a>],
        mut files: Vec<usize>,
    ) {
        identities.sort_by_key(|identity| identity.id);
        files.sort_by_cached_key(|&file| (folder.foreign(file), folder.path(file)));
        // If identities outnumber equivalent files, share the last file.
        for (i, &identity) in identities.iter().enumerate() {
            self.matches.push((identity, files[i.min(files.len() - 1)]));
            self.verified.insert(identity.id);
        }
    }

    fn assign_names<'m>(
        &mut self,
        folder: &Folder<'_>,
        fallback: Vec<Identity<'a>>,
        aliases: impl Fn(u32) -> &'m [WaveMetadata],
    ) {
        let claimed = self.matches.iter().map(|&(_, file)| file).collect();
        let mut owners: HashMap<usize, Choice<u32>> = HashMap::new();
        let mut proposals = Vec::new();
        for identity in fallback {
            let names = std::iter::once(identity.entry).chain(aliases(identity.entry.native_id));
            if let Some((evidence, file)) =
                folder.best_file(identity, names, &claimed, &mut self.unverified)
            {
                owners.entry(file).or_default().offer(evidence, identity.id);
                proposals.push((identity, file));
            }
        }
        // Do not guess if multiple IDs tie for the same file.
        for (identity, file) in proposals {
            if owners[&file]
                .winner()
                .is_some_and(|(_, id)| id == identity.id)
            {
                self.matches.push((identity, file));
                self.unverified.remove(&identity.id);
            }
        }
    }

    /// Commit only after every identity and conflict check succeeds.
    pub(super) fn apply(self, library: &mut Library) -> usize {
        let count = self.matches.len();
        for (identity, file) in self.matches {
            let sample = identity.adopt(&library.samples[file]);
            let Some(path) = sample.wav_path.clone() else {
                continue;
            };
            library
                .sources
                .insert(sample.id, AudioSource::Wave { path, origin: None });
            library.by_id.insert(sample.id, library.samples.len());
            library.samples.push(sample);
        }
        library.verified.extend(self.verified);
        library.duplicate_copies.extend(
            self.duplicates
                .into_iter()
                .filter_map(|file| library.samples[file].wav_path.clone()),
        );
        // Keep the first folder that had a different recording.
        for (id, file) in self.unverified {
            if let Some(path) = &library.samples[file].wav_path {
                library.unverified.entry(id).or_insert_with(|| path.clone());
            }
        }
        if let Some(binding) = self.binding {
            library.bindings.push(binding);
        }
        count
    }
}

struct Folder<'a> {
    samples: &'a [Sample],
    index: &'a RootIndex,
    product: Product,
}

impl Folder<'_> {
    fn path(&self, file: usize) -> &Path {
        self.samples[file]
            .wav_path
            .as_deref()
            .unwrap_or(Path::new(""))
    }

    fn foreign(&self, file: usize) -> bool {
        in_foreign_product_folder(self.path(file), &self.index.root, self.product)
    }

    fn best_file<'m>(
        &self,
        identity: Identity<'_>,
        names: impl Iterator<Item = &'m WaveMetadata>,
        claimed: &HashSet<usize>,
        unverified: &mut HashMap<u32, usize>,
    ) -> Option<(Evidence, usize)> {
        let mut choice = Choice::default();
        for name in names {
            let code = name.code.replace('\\', "/");
            let stem = Path::new(&code)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy();
            for (files, evidence) in [
                (self.index.by_label.get(&name.label_key), Evidence::Label),
                (self.index.by_name.get(&compact_name(&stem)), Evidence::Code),
            ] {
                for &file in files.into_iter().flatten() {
                    if claimed.contains(&file) || self.excluded(identity, name, file, evidence) {
                        continue;
                    }
                    if conflicting_audio(identity, &self.samples[file]) {
                        unverified.entry(identity.id).or_insert(file);
                    } else {
                        choice.offer(evidence, file);
                    }
                }
            }
        }
        choice.winner()
    }

    fn excluded(
        &self,
        identity: Identity<'_>,
        name: &WaveMetadata,
        file: usize,
        evidence: Evidence,
    ) -> bool {
        let sample = &self.samples[file];
        if evidence == Evidence::Label && (self.foreign(file) || !category_matches(sample, name)) {
            return true;
        }
        let frames = f64::from(sample.frame_count) * f64::from(legacy_format::NATIVE_SAMPLE_RATE)
            / f64::from(sample.sample_rate);
        (frames - f64::from(identity.entry.frame_count)).abs() > 4.0
    }
}

fn category_matches(sample: &Sample, name: &WaveMetadata) -> bool {
    canonical_group(&sample.group_name) == canonical_group(&name.group_name)
        || sample.group_name == "Wave"
        || product_folder_hint(&sample.group_name).is_some()
}

fn conflicting_audio(identity: Identity<'_>, file: &Sample) -> bool {
    matches!(
        (identity.digest, comparable_digest(file)),
        (Some(expected), Some(actual)) if expected != actual
    )
}
