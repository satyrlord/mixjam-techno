//! Opening WAV folders as libraries: the scan entry points, the per-product
//! registration of the files found, and the identification of each product's
//! sounds from the catalog.

use super::{
    AudioSource, Library, Sample,
    naming::compact_name,
    scan::{
        SCAN_CANCELLED, ScanCache, ScanProgress, check_library_folders, list_wav_folder, probe_all,
    },
};
use crate::products::{IMPORTED_ID_START, LibraryBinding, Product};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

mod identification;

impl Library {
    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn open_wav_folder(root: &Path, source_bpm: f64) -> Result<Self, String> {
        Self::open_wav_folder_with(root, source_bpm, None, None)
    }

    /// Open a WAV folder as a library, with progress reporting, cancellation,
    /// and a probe cache, for a scan that runs on another thread. The local
    /// corpus tools in `examples/` use it.
    pub fn open_wav_folder_with(
        root: &Path,
        source_bpm: f64,
        progress: Option<&ScanProgress>,
        cache: Option<&mut ScanCache>,
    ) -> Result<Self, String> {
        Self::open_wav_folders_with(&[root.to_path_buf()], source_bpm, progress, cache)
    }

    /// Open up to [`super::MAX_LIBRARY_FOLDERS`] WAV folders as one library. One
    /// progress total covers every folder. A folder that cannot be read, or
    /// that has no readable WAV, is left out and listed in
    /// [`Self::unloaded_roots`]; the other folders load. The scan fails only
    /// when no folder loads, or when it is cancelled. A product's provider is
    /// the first folder, in list order, that identifies any of its samples;
    /// later folders fill only the identities that earlier folders lack. A
    /// later folder's WAV whose audio is identical to an identity that an
    /// earlier folder serves is counted in [`Self::duplicate_copies`], not
    /// listed as a separate sound.
    pub fn open_wav_folders_with(
        roots: &[PathBuf],
        source_bpm: f64,
        progress: Option<&ScanProgress>,
        cache: Option<&mut ScanCache>,
    ) -> Result<Self, String> {
        // One reading of the catalogs serves the whole scan.
        let catalogs = crate::catalog::catalogs();
        Self::open_wav_folders_identified(
            roots,
            source_bpm,
            progress,
            cache,
            |product| catalogs.identities(product),
            |product, id| catalogs.aliases(product, id),
            crate::source_tempo::SourceTempos::for_catalogs(catalogs),
        )
    }

    /// [`Self::open_wav_folders_with`] with the identity catalogs that
    /// `metadata` returns for each product.
    pub(super) fn open_wav_folders_identified<'m>(
        roots: &[PathBuf],
        source_bpm: f64,
        progress: Option<&ScanProgress>,
        mut cache: Option<&mut ScanCache>,
        metadata: impl Fn(Product) -> &'m [crate::catalog::WaveMetadata],
        aliases: impl Fn(Product, u32) -> &'m [crate::catalog::WaveMetadata] + Copy,
        evidence: &crate::source_tempo::SourceTempos,
    ) -> Result<Self, String> {
        check_library_folders(roots)?;
        if !source_bpm.is_finite() || source_bpm <= 0.0 {
            return Err("The WAV folder needs a finite positive source tempo.".into());
        }
        let cancelled = || progress.is_some_and(ScanProgress::is_cancelled);
        let mut library = Self::empty();
        let mut unloaded = Vec::new();
        let mut listings = Vec::new();
        for root in roots {
            match list_wav_folder(root, progress) {
                Ok(listing) => {
                    library.wav_roots.push(listing.root.clone());
                    listings.push(listing);
                }
                Err(_) if cancelled() => return Err(SCAN_CANCELLED.into()),
                Err(error) => {
                    let root = fs::canonicalize(root).unwrap_or_else(|_| root.clone());
                    library.wav_roots.push(root.clone());
                    unloaded.push((root, error));
                }
            }
        }
        if let Some(cache) = cache.as_deref_mut() {
            cache.forget_unlisted(&listings);
        }
        let paths: Vec<PathBuf> = listings
            .iter()
            .flat_map(|listing| listing.paths.iter().cloned())
            .collect();
        let mut probes = probe_all(&paths, progress, cache)?.into_iter();
        drop(paths);
        for listing in listings {
            let root = listing.root.clone();
            let probes = probes.by_ref().take(listing.paths.len()).collect();
            match library.import_listing(listing, probes, source_bpm, evidence) {
                Ok((_, tempos, skipped)) => {
                    library.folder_tempos.extend(tempos);
                    library.skipped_waves.extend(skipped);
                }
                Err(error) => unloaded.push((root, error)),
            }
        }
        if unloaded.len() == roots.len() {
            return Err(match &unloaded[..] {
                [(_, error)] => error.clone(),
                _ => format!(
                    "No library folder could be loaded. {}",
                    unloaded
                        .iter()
                        .map(|(root, error)| format!("{}: {error}", root.display()))
                        .collect::<Vec<_>>()
                        .join(" ")
                ),
            });
        }
        unloaded.sort_by_key(|(root, _)| library.wav_roots.iter().position(|known| known == root));
        library.unloaded_roots = unloaded;
        let loaded: Vec<PathBuf> = library
            .wav_roots
            .iter()
            .filter(|root| {
                !library
                    .unloaded_roots
                    .iter()
                    .any(|(failed, _)| failed == *root)
            })
            .cloned()
            .collect();
        let root_indices: Vec<RootIndex> = loaded
            .iter()
            .map(|root| RootIndex::build(&library.samples, root))
            .collect::<Result<_, _>>()?;
        for product in Product::ALL {
            library.register_wav_folders_indexed(
                product,
                &root_indices,
                metadata(product),
                |id| aliases(product, id),
            )?;
        }
        // A folder later in the list can serve an identity that an earlier
        // folder only had a different recording of.
        library
            .unverified
            .retain(|id, _| !library.by_id.contains_key(id));
        // A display label and duration cannot distinguish different native IDs.
        // Keep ambiguous files as ordinary WAVs until their path identifies them.
        // Identities whose audio digest matched may share one file: the audio
        // is identical under each of them.
        let mut owners: HashMap<PathBuf, Vec<u32>> = HashMap::new();
        for (id, path) in library.samples.iter().filter_map(|sample| {
            (sample.id < IMPORTED_ID_START && !library.verified.contains(&sample.id))
                .then_some(sample.wav_path.as_ref())
                .flatten()
                .map(|path| (sample.id, path))
        }) {
            owners.entry(path.clone()).or_default().push(id);
        }
        let ambiguous: HashSet<_> = owners
            .values()
            .filter(|ids| ids.len() > 1)
            .flatten()
            .copied()
            .collect();
        library
            .samples
            .retain(|sample| !ambiguous.contains(&sample.id));
        library.bindings.retain(|binding| {
            library.samples.iter().any(|sample| {
                Product::sample_key(sample.id)
                    .is_some_and(|(product, _)| product == binding.product)
            })
        });
        let native_paths: HashSet<_> = library
            .samples
            .iter()
            .filter(|sample| sample.id < IMPORTED_ID_START)
            .filter_map(|sample| sample.wav_path.clone())
            .collect();
        // A copy that serves another identity is not a duplicate.
        let mut duplicates = std::mem::take(&mut library.duplicate_copies);
        duplicates.retain(|path| !native_paths.contains(path));
        duplicates.sort();
        duplicates.dedup();
        library.samples.retain(|sample| {
            sample.id < IMPORTED_ID_START
                || sample.wav_path.as_ref().is_none_or(|path| {
                    !native_paths.contains(path) && duplicates.binary_search(path).is_err()
                })
        });
        library.duplicate_copies = duplicates;
        library.reindex();
        library
            .sources
            .retain(|id, _| library.by_id.contains_key(id));
        Ok(library)
    }

    /// Attach factual native identities to already validated WAVs in this root.
    /// The catalog audio digest identifies a file regardless of its name or
    /// folder. Identities without a digest match fall back to a native code
    /// filename, or a label, category, and duration; a file whose audio is
    /// known to differ from the original stays unidentified and is reported.
    /// A partial folder is valid. A song reports the identities that it lacks.
    pub fn register_wav_product(
        &mut self,
        product: Product,
        root: &Path,
        metadata: &[crate::catalog::WaveMetadata],
    ) -> Result<usize, String> {
        if self.source_root(product).is_some() {
            return Err(format!(
                "{} already has a sample provider.",
                product.label()
            ));
        }
        self.identify_wav_product(product, root, metadata, false, |_| &[])
    }

    /// Fill the identities that this product's provider lacks from another
    /// library folder's WAVs. The provider and its folder stay the same, and
    /// identities the library already has keep their files.
    #[cfg(test)]
    pub(super) fn supplement_wav_product(
        &mut self,
        product: Product,
        root: &Path,
        metadata: &[crate::catalog::WaveMetadata],
    ) -> Result<usize, String> {
        if self.source_root(product).is_none() {
            return Err(format!("{} has no sample provider.", product.label()));
        }
        self.identify_wav_product(product, root, metadata, true, |_| &[])
    }

    /// Identify one product in library folders, in list order: the first
    /// folder that identifies any of its samples becomes its provider, and
    /// each later folder fills only the identities still missing.
    #[cfg(test)]
    pub(super) fn register_wav_folders(
        &mut self,
        product: Product,
        roots: &[PathBuf],
        metadata: &[crate::catalog::WaveMetadata],
    ) -> Result<(), String> {
        for root in roots {
            let supplement = self.source_root(product).is_some();
            self.identify_wav_product(product, root, metadata, supplement, |_| &[])?;
        }
        Ok(())
    }

    fn register_wav_folders_indexed<'m>(
        &mut self,
        product: Product,
        roots: &[RootIndex],
        metadata: &[crate::catalog::WaveMetadata],
        aliases: impl Fn(u32) -> &'m [crate::catalog::WaveMetadata] + Copy,
    ) -> Result<(), String> {
        for index in roots {
            let supplement = self.source_root(product).is_some();
            self.identify_wav_product_indexed(product, index, metadata, supplement, aliases)?;
        }
        Ok(())
    }

    pub(super) fn identify_wav_product<'m>(
        &mut self,
        product: Product,
        root: &Path,
        metadata: &[crate::catalog::WaveMetadata],
        supplement: bool,
        aliases: impl Fn(u32) -> &'m [crate::catalog::WaveMetadata],
    ) -> Result<usize, String> {
        let index = RootIndex::build(&self.samples, root)?;
        self.identify_wav_product_indexed(product, &index, metadata, supplement, aliases)
    }

    fn identify_wav_product_indexed<'m>(
        &mut self,
        product: Product,
        index: &RootIndex,
        metadata: &[crate::catalog::WaveMetadata],
        supplement: bool,
        aliases: impl Fn(u32) -> &'m [crate::catalog::WaveMetadata],
    ) -> Result<usize, String> {
        let plan = identification::Registration::plan(
            self, product, index, metadata, supplement, aliases,
        )?;
        Ok(plan.apply(self))
    }

    /// Whether the sample folder supplies under half of this product's
    /// catalog, as when it only shares some audio with another product.
    pub fn is_sparse_wav_product(&self, product: Product) -> bool {
        self.is_sparse_wav_product_with_count(product, crate::catalog::identities(product).len())
    }

    pub(super) fn is_sparse_wav_product_with_count(
        &self,
        product: Product,
        catalog_count: usize,
    ) -> bool {
        if self.has_original_provider(product) || !self.is_wav_product(product) {
            return false;
        }
        let found = self
            .samples
            .iter()
            .filter(|sample| Product::sample_key(sample.id).is_some_and(|(p, _)| p == product))
            .count();
        found * 2 < catalog_count
    }
}

/// Old scan caches can contain digests for other rates or tiny files.
/// Their samples cannot establish identity against native 44.1 kHz PCM.
fn comparable_digest(sample: &Sample) -> Option<[u8; 16]> {
    sample.digest.filter(|_| {
        sample.sample_rate == legacy_format::NATIVE_SAMPLE_RATE
            && sample.channels == 1
            && sample.frame_count > 2
    })
}

/// Per-root sample lookup built once per folder scan and shared across products.
struct RootIndex {
    root: PathBuf,
    by_name: HashMap<String, Vec<usize>>,
    by_label: HashMap<String, Vec<usize>>,
    by_digest: HashMap<([u8; 16], u32), Vec<usize>>,
}

impl RootIndex {
    fn build(samples: &[Sample], root: &Path) -> Result<Self, String> {
        let root = fs::canonicalize(root).map_err(|e| e.to_string())?;
        // File names by compact form, for archive codes, and by label key,
        // for the original's sound names, which catalogs keep only as keys.
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
        let mut by_label: HashMap<String, Vec<usize>> = HashMap::new();
        let mut by_digest: HashMap<([u8; 16], u32), Vec<usize>> = HashMap::new();
        let mut seen_paths = HashSet::new();
        for (index, sample) in samples.iter().enumerate() {
            let Some(path) = &sample.wav_path else {
                continue;
            };
            if !path.starts_with(&root) || !seen_paths.insert(path) {
                continue;
            }
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let compact = compact_name(&name);
            if !compact.is_empty() {
                by_label
                    .entry(crate::catalog::label_key(&name))
                    .or_default()
                    .push(index);
            }
            by_name.entry(compact).or_default().push(index);
            if let Some(digest) = comparable_digest(sample) {
                by_digest
                    .entry((digest, sample.frame_count))
                    .or_default()
                    .push(index);
            }
        }
        Ok(Self {
            root,
            by_name,
            by_label,
            by_digest,
        })
    }
}
