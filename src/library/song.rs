//! Resolve only sources referenced by this song. Folder paths are search
//! locations, never a request to enumerate a folder or build a palette.
use super::{Library, ScanCache, compact_name};
use crate::{
    catalog,
    products::{LibraryBinding, Product},
    project_io, safe_path,
};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

impl Library {
    /// Copy the exact source records for the playing clips. Going back to
    /// Player must not probe files or copy the Editor's folder inventory.
    pub(crate) fn song_subset(&self, project: &mut crate::engine::Project) -> Self {
        let used: HashSet<_> = project.clips.iter().map(|clip| clip.sample_id).collect();
        let products: HashSet<_> = used
            .iter()
            .filter_map(|&id| Product::sample_key(id).map(|(product, _)| product))
            .collect();
        let mut subset = self.selected_sources(&used);
        subset.bindings = self
            .bindings
            .iter()
            .filter(|binding| products.contains(&binding.product))
            .cloned()
            .collect();
        project
            .libraries
            .retain(|binding| products.contains(&binding.product));
        project.imported_samples = project
            .imported_samples
            .iter()
            .filter(|sample| used.contains(&sample.id))
            .cloned()
            .collect();
        project
            .missing_samples
            .retain(|sample| used.contains(&sample.id));
        project.prune_sample_conflicts();
        subset.reserve_missing_samples(&project.missing_samples);
        subset
    }

    /// Source records in their original order, without caches or folder data.
    pub(crate) fn selected_sources(&self, used: &HashSet<u32>) -> Self {
        let mut subset = Self::empty();
        let mut indices: Vec<_> = used.iter().filter_map(|id| self.by_id.get(id)).collect();
        indices.sort_unstable();
        for &index in indices {
            let sample = &self.samples[index];
            let id = sample.id;
            subset.samples.push(sample.clone());
            if let Some(source) = self.sources.get(&id) {
                subset.sources.insert(id, source.clone());
            }
            if self.verified.contains(&id) {
                subset.verified.insert(id);
            }
        }
        subset.reindex();
        subset
    }

    pub(crate) fn for_song(roots: &[PathBuf]) -> Self {
        Self {
            wav_roots: roots.iter().filter_map(|root| local_folder(root)).collect(),
            song_lookup: Some(Default::default()),
            ..Self::empty()
        }
    }

    pub(crate) fn is_song_lookup(&self) -> bool {
        self.song_lookup.is_some()
    }

    /// The cache is a source of path hints only. It stays unopened for
    /// songs with working external WAV paths and no native IDs.
    fn song_cache(&self) -> &ScanCache {
        self.song_lookup
            .as_ref()
            .expect("song lookup")
            .get_or_init(|| project_io::load_scan_cache(&project_io::data_root()))
    }

    pub(crate) fn cached_song_paths(&self, name: &str) -> Vec<PathBuf> {
        if self.wav_roots.is_empty() {
            return Vec::new();
        }
        self.song_cache()
            .hints()
            .filter(|(path, _)| {
                path.file_name()
                    .is_some_and(|file| file.eq_ignore_ascii_case(name))
            })
            .filter(|(path, _)| self.wav_roots.iter().any(|root| usable_path(path, root)))
            .map(|(path, _)| path.to_path_buf())
            .collect()
    }

    pub(crate) fn load_song_ids(&mut self, used: &HashSet<u32>, saved: &[LibraryBinding]) {
        let mut products: HashMap<Product, HashSet<u32>> = HashMap::new();
        for &id in used {
            if let Some((product, _)) = Product::sample_key(id)
                && self.sample_by_id(id).is_none()
            {
                products.entry(product).or_default().insert(id);
            }
        }
        if products.is_empty() {
            return;
        }
        let settings =
            project_io::load_library_config(&project_io::data_root()).unwrap_or_default();
        for product in Product::ALL {
            if let Some(ids) = products.remove(&product) {
                let bound = saved
                    .iter()
                    .chain(&settings)
                    .filter(|binding| binding.product == product)
                    .filter_map(|binding| local_folder(&binding.root));
                let roots = bound
                    .chain(self.wav_roots.iter().cloned())
                    .collect::<Vec<_>>();
                self.load_song_product(product, ids, roots);
            }
        }
    }

    fn load_song_product(&mut self, product: Product, mut ids: HashSet<u32>, roots: Vec<PathBuf>) {
        let mut tried = HashSet::new();
        for root in roots {
            if ids.is_empty() {
                break;
            }
            if !tried.insert(root.clone()) {
                continue;
            }
            let source = self.song_source(product, &root, &ids);
            let Ok(source) = source else { continue };
            let before = self.samples.len();
            self.supplement_loaded_ids(product, &source, &ids);
            if self.samples.len() > before && self.source_root(product).is_none() {
                self.bindings.push(LibraryBinding { product, root });
            }
            ids.retain(|id| self.sample_by_id(*id).is_none());
        }
    }

    fn song_source(
        &self,
        product: Product,
        root: &Path,
        ids: &HashSet<u32>,
    ) -> Result<Self, String> {
        if catalog::has_native_catalog(product, root) {
            let native = ids
                .iter()
                .filter_map(|&id| Product::sample_key(id).map(|(_, key)| key))
                .collect();
            catalog::load_selected(product, root, Some(&native))
                .and_then(|samples| Self::from_native_samples(product, root, samples))
        } else {
            self.song_waves(product, root, ids)
        }
    }

    fn song_waves(
        &self,
        product: Product,
        root: &Path,
        ids: &HashSet<u32>,
    ) -> Result<Self, String> {
        let catalogs = catalog::catalogs();
        let wanted = Wanted::new(product, ids, root);
        let mut files = Self::empty();
        for path in wanted.paths(root, self.song_cache()) {
            let group = path
                .parent()
                .filter(|parent| *parent != root)
                .and_then(Path::file_name)
                .and_then(|name| name.to_str())
                .unwrap_or("Wave");
            let _ = files.import_wav_with_tempo(&path, None, group, 140.0);
        }
        if !files.samples.is_empty() {
            // Check the fresh audio against all identities for this product
            // so that a label shared by two IDs does not break the tie.
            files.identify_wav_product(
                product,
                root,
                catalogs.identities(product),
                false,
                |key| catalogs.aliases(product, key),
            )?;
        }
        Ok(files)
    }

    pub(crate) fn finish_song_lookup(&mut self, used: &HashSet<u32>) {
        self.song_lookup = None;
        self.wav_roots.clear();
        // Drum patterns become retained WAVs. Drop their input pads.
        self.samples.retain(|sample| used.contains(&sample.id));
        self.sources.retain(|id, _| used.contains(id));
        self.verified.retain(|id| used.contains(id));
        self.reindex();
        self.bindings.retain(|binding| {
            self.samples.iter().any(|sample| {
                Product::sample_key(sample.id).is_some_and(|(owner, _)| owner == binding.product)
            })
        });
    }
}

fn local_folder(root: &Path) -> Option<PathBuf> {
    if !safe_path::is_safe_local_path(root) {
        return None;
    }
    fs::canonicalize(root)
        .ok()
        .filter(|path| safe_path::is_safe_local_path(path) && path.is_dir())
}

fn usable_path(path: &Path, root: &Path) -> bool {
    super::is_within(path, root)
        && safe_path::is_safe_local_path(path)
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
        && fs::canonicalize(path).is_ok_and(|resolved| super::is_within(&resolved, root))
}

#[derive(Default)]
struct Wanted {
    direct: HashSet<PathBuf>,
    codes: HashSet<String>,
    labels: HashSet<String>,
    audio: HashSet<([u8; 16], u32)>,
}

impl Wanted {
    fn new(product: Product, ids: &HashSet<u32>, root: &Path) -> Self {
        let mut wanted = Self::default();
        for &id in ids {
            let Some((_, key)) = Product::sample_key(id) else {
                continue;
            };
            let entries = catalog::identity(product, key)
                .into_iter()
                .chain(catalog::catalogs().aliases(product, key));
            for entry in entries {
                if let Some(digest) = entry.pcm_identity() {
                    wanted.audio.insert((digest, entry.frame_count));
                }
                wanted.labels.insert(entry.label_key.clone());
                let code = entry.code.replace('\\', "/");
                if let Some(stem) = Path::new(&code).file_stem() {
                    wanted.codes.insert(compact_name(&stem.to_string_lossy()));
                    wanted.direct.insert(root.join(stem).with_extension("wav"));
                    wanted.direct.insert(root.join(&code).with_extension("wav"));
                    // Multi-volume saves retain each source under its global ID.
                    wanted
                        .direct
                        .insert(root.join(id.to_string()).join(stem).with_extension("wav"));
                }
            }
        }
        wanted
    }

    fn paths(mut self, root: &Path, cache: &ScanCache) -> Vec<PathBuf> {
        for (path, probe) in cache.hints() {
            if !super::is_within(path, root) {
                continue;
            }
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            if probe
                .digest
                .is_some_and(|digest| self.audio.contains(&(digest, probe.frame_count)))
                || self.codes.contains(&compact_name(&name))
                || self.labels.contains(&catalog::label_key(&name))
            {
                self.direct.insert(path.to_path_buf());
            }
        }
        let mut paths: Vec<_> = self
            .direct
            .into_iter()
            .filter(|path| usable_path(path, root))
            .collect();
        paths.sort();
        paths
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::scan::{ScanCache, WavProbe};

    #[test]
    fn wanted_paths_find_gen1_code_subfolders_and_case_folded_cache_hints() {
        let folder = crate::test_folder::TestFolder::new("song-wanted-paths");
        let root = local_folder(&folder).unwrap();
        let entry = crate::catalog::identities(Product::D1)
            .iter()
            .find(|item| item.code.contains('/') || item.code.contains('\\'))
            .expect("D1 catalog includes subfolder codes");
        let id = Product::D1.global_sample_id(entry.native_id).unwrap();
        let relative = entry.code.replace('\\', "/");
        let direct_wav = root.join(&relative).with_extension("wav");
        fs::create_dir_all(direct_wav.parent().unwrap()).unwrap();
        fs::write(&direct_wav, b"RIFF").unwrap();

        let wanted = Wanted::new(Product::D1, &HashSet::from([id]), &root);
        let found = wanted.paths(&root, &ScanCache::default());
        assert_eq!(found, [fs::canonicalize(&direct_wav).unwrap()]);

        let relocated = root.join("MovedPack").join(direct_wav.file_name().unwrap());
        fs::create_dir_all(relocated.parent().unwrap()).unwrap();
        fs::write(&relocated, b"RIFF").unwrap();
        fs::remove_file(&direct_wav).unwrap();

        let mut cache = ScanCache::default();
        let folded = PathBuf::from(relocated.to_string_lossy().to_uppercase());
        let stamp = ScanCache::stamp(&relocated).unwrap();
        cache.insert(
            &folded,
            stamp,
            WavProbe {
                frame_count: entry.frame_count.max(4),
                sample_rate: 44_100,
                channels: 1,
                length: 16,
                digest: entry.pcm_identity(),
            },
        );
        let wanted = Wanted::new(Product::D1, &HashSet::from([id]), &root);
        let found = wanted.paths(&root, &cache);
        assert_eq!(found.len(), 1);
        assert_eq!(
            fs::canonicalize(&found[0]).unwrap(),
            fs::canonicalize(&relocated).unwrap()
        );
    }
}
