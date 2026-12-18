//! Runtime scene tags and the native learned director for
//! Semantic Visualizer voyages.
//!
//! Reads `assets/visualizer/scene-tags.json` at run time so trigger words and
//! scene tags can be edited without recompiling. Matches section bookmarks and
//! unmuted clip metadata on whole-word boundaries. Live lookahead uses clip
//! density and categories for mood. MP4 export uses analyzed audio.

use super::sequencer::is_excluded;
use super::shaders::{LANDSCAPE_CYCLE, PRESET_COUNT, PRESETS, voyage};
use mixjam_techno::application::analysis::{BandFeatures, SoundEvidence};
pub(super) use mixjam_techno::application::visualizer_director::Direction;
use mixjam_techno::application::visualizer_director::{self, Landscape};
use mixjam_techno::application::{
    SampleClipTag, SampleTrackMap, SceneBrightnessTier, SceneEnergyTier, SceneTagFile,
    SceneTagProfile, Section, TICKS_PER_BAR, read_visualizer_scene_tags,
};
use std::collections::HashMap;
use std::sync::Arc;

const SECTION_TAG_WEIGHT: f32 = 3.0;
const SONG_TITLE_WEIGHT: f32 = 0.5;
const DRUM_BASS_WEIGHT: f32 = 0.35;
const MOOD_TAG_SCALE: f32 = 0.70;
const RECENCY_PENALTY_BASE: f32 = 3.6;
const NARRATIVE_TIEBREAK: f32 = 0.025;

#[derive(Clone, Debug)]
pub(super) struct SceneProfile {
    pub(super) tags: Vec<usize>,
    pub(super) energy: SceneEnergyTier,
    pub(super) brightness: SceneBrightnessTier,
}

/// Compiled lookup tables from `assets/visualizer/scene-tags.json`.
#[derive(Clone, Debug, Default)]
pub(super) struct SceneTagCatalog {
    #[cfg(test)]
    replay: Option<Arc<replay::Recorder>>,
    tag_scales: Vec<f32>,
    model_tags: Vec<Option<usize>>,
    single_triggers: HashMap<String, Vec<usize>>,
    phrase_triggers: Vec<(Vec<String>, usize)>,
    scenes: Vec<Option<SceneProfile>>,
}

impl SceneTagCatalog {
    /// Load `assets/visualizer/scene-tags.json` at run time; fall back cleanly
    /// to an empty catalog if unavailable or malformed.
    pub(super) fn load_runtime() -> Arc<Self> {
        let parsed = read_visualizer_scene_tags().ok().map(Self::from_file);
        Arc::new(parsed.unwrap_or_default())
    }

    pub(super) fn from_file(raw: SceneTagFile) -> Self {
        let mut tag_names: Vec<String> = raw.tags.keys().cloned().collect();
        tag_names.sort();
        let tag_ids: HashMap<String, usize> = tag_names
            .iter()
            .enumerate()
            .map(|(idx, name)| (name.clone(), idx))
            .collect();
        let (single_triggers, phrase_triggers) = compile_triggers(&raw.tags, &tag_ids);
        let scenes = compile_scenes(&raw.scenes, &tag_ids);
        let tag_scales = tag_names.iter().map(|name| tag_scale_for(name)).collect();
        Self {
            #[cfg(test)]
            replay: None,
            tag_scales,
            model_tags: tag_names
                .iter()
                .map(|name| visualizer_director::TAGS.iter().position(|&s| s == name))
                .collect(),
            single_triggers,
            phrase_triggers,
            scenes,
        }
    }

    pub(super) fn match_text(&self, text: &str, out: &mut HashMap<usize, u32>) {
        let mut tokens = tokenize(text);
        self.clear_negated_words(&mut tokens);
        for token in &tokens {
            if let Some(ids) = self.single_triggers.get(token) {
                for &id in ids {
                    *out.entry(id).or_insert(0) += 1;
                }
            }
        }
        for (phrase, tag_id) in &self.phrase_triggers {
            if tokens.windows(phrase.len()).any(|words| words == phrase) {
                *out.entry(*tag_id).or_insert(0) += 1;
            }
        }
    }

    fn clear_negated_words(&self, tokens: &mut [String]) {
        let mut index = 0;
        while let Some(token) = tokens.get(index) {
            index += 1;
            if !is_negation(token) || index == tokens.len() {
                continue;
            }
            let count = self
                .phrase_triggers
                .iter()
                .filter(|(phrase, _)| tokens[index..].starts_with(phrase))
                .map(|(phrase, _)| phrase.len())
                .max()
                .unwrap_or(1);
            tokens[index - 1..index + count].fill(String::new());
            index += count;
        }
    }

    fn section_role(&self, name: &str) -> Option<usize> {
        let mut words = tokenize(name);
        self.clear_negated_words(&mut words);
        for (i, word) in words.iter().enumerate() {
            match word.as_str() {
                "climax" | "crescendo" | "drop" => return Some(0),
                "outro" | "coda" | "fadeout" => return Some(1),
                "fade" if words.get(i + 1).is_some_and(|next| next == "out") => return Some(1),
                _ => {}
            }
        }
        None
    }

    pub(super) fn scene_profile(&self, preset: usize) -> Option<&SceneProfile> {
        self.scenes.get(preset).and_then(Option::as_ref)
    }
}

type TriggerTables = (HashMap<String, Vec<usize>>, Vec<(Vec<String>, usize)>);

fn compile_triggers(
    raw_tags: &HashMap<String, Vec<String>>,
    tag_ids: &HashMap<String, usize>,
) -> TriggerTables {
    let mut singles: HashMap<String, Vec<usize>> = HashMap::new();
    let mut phrases: Vec<(Vec<String>, usize)> = Vec::new();
    let mut keys: Vec<&String> = raw_tags.keys().collect();
    keys.sort();
    for key in keys {
        let tag_id = tag_ids[key];
        for word in &raw_tags[key] {
            let tokens = tokenize(word);
            if tokens.len() == 1 {
                let list = singles.entry(tokens[0].clone()).or_default();
                if !list.contains(&tag_id) {
                    list.push(tag_id);
                }
            } else if tokens.len() > 1 {
                phrases.push((tokens, tag_id));
            }
        }
    }
    (singles, phrases)
}

fn compile_scenes(
    raw_scenes: &HashMap<String, SceneTagProfile>,
    tag_ids: &HashMap<String, usize>,
) -> Vec<Option<SceneProfile>> {
    let mut scenes = vec![None; PRESET_COUNT];
    for (idx, preset) in PRESETS.iter().enumerate() {
        let key = match preset.backdrop {
            Some(files) => files.color.trim_end_matches(".png").to_owned(),
            None => preset.name.to_ascii_lowercase().replace(' ', "-"),
        };
        let Some(raw) = raw_scenes.get(&key) else {
            continue;
        };
        let mut tags = Vec::new();
        for name in &raw.tags {
            if let Some(&id) = tag_ids.get(name)
                && !tags.contains(&id)
            {
                tags.push(id);
            }
        }
        scenes[idx] = Some(SceneProfile {
            tags,
            energy: raw.energy,
            brightness: raw.brightness,
        });
    }
    scenes
}

/// Split text into lowercase word tokens on delimiters and camelCase boundaries.
pub(super) fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut prev_lower = false;
    for ch in text.chars() {
        if !ch.is_alphanumeric() {
            flush_token(&mut current, &mut tokens);
            prev_lower = false;
            continue;
        }
        if prev_lower && ch.is_uppercase() {
            flush_token(&mut current, &mut tokens);
        }
        current.extend(ch.to_lowercase());
        prev_lower = ch.is_lowercase();
    }
    flush_token(&mut current, &mut tokens);
    tokens
}

fn flush_token(current: &mut String, tokens: &mut Vec<String>) {
    if current.is_empty() {
        return;
    }
    let token = std::mem::take(current);
    let trimmed = token.trim_end_matches(|c: char| c.is_ascii_digit());
    if trimmed.len() >= 3
        && trimmed.len() < token.len()
        && trimmed.chars().all(char::is_alphabetic)
        && !matches!(token.as_str(), "tb303" | "tr808" | "tr909")
    {
        tokens.push(trimmed.to_owned());
    } else {
        tokens.push(token);
    }
}

/// Compact energy and spectral brightness summary (`0.0..=1.0`) for one bar or window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct WindowMood {
    pub(super) energy: f32,
    pub(super) brightness: f32,
}

impl Default for WindowMood {
    fn default() -> Self {
        Self {
            energy: 0.5,
            brightness: 0.5,
        }
    }
}

impl WindowMood {
    pub(super) fn from_bands(bands: &BandFeatures) -> Self {
        let low = bands.slow[0] + bands.slow[1];
        let high = bands.slow[2] + bands.slow[3];
        let total = low + high;
        let brightness = if total > 1e-4 {
            (high / total).clamp(0.0, 1.0)
        } else {
            0.5
        };
        let energy = (bands.level * 0.65 + (total * 0.25).min(1.0) * 0.35).clamp(0.0, 1.0);
        Self { energy, brightness }
    }
}

/// Precomputed per-bar DSP mood profile for offline MP4 export lookahead.
pub(super) fn bar_moods_from_frames(
    frames: &[BandFeatures],
    fps: u32,
    bpm: f64,
) -> Vec<WindowMood> {
    if frames.is_empty() || fps == 0 || bpm <= 0.0 {
        return Vec::new();
    }
    let bars_per_frame = (bpm / 240.0) / f64::from(fps);
    let total_bars = ((frames.len() as f64) * bars_per_frame).ceil().max(1.0) as usize;
    let mut sums = vec![(0.0_f32, 0.0_f32, 0_u32); total_bars];
    for (idx, frame) in frames.iter().enumerate() {
        let bar = ((idx as f64) * bars_per_frame).floor() as usize;
        if let Some(slot) = sums.get_mut(bar) {
            let mood = WindowMood::from_bands(frame);
            slot.0 += mood.energy;
            slot.1 += mood.brightness;
            slot.2 += 1;
        }
    }
    sums.into_iter()
        .map(|(e, b, n)| {
            if n == 0 {
                WindowMood::default()
            } else {
                WindowMood {
                    energy: e / n as f32,
                    brightness: b / n as f32,
                }
            }
        })
        .collect()
}

/// Song metadata and optional offline audio summary fed into semantic scoring.
#[derive(Clone, Copy)]
pub(super) struct SemanticContext<'a> {
    pub(super) catalog: &'a SceneTagCatalog,
    pub(super) sample_map: Option<&'a Arc<SampleTrackMap>>,
    pub(super) sections: &'a [Section],
    pub(super) audio_bars: Option<&'a [WindowMood]>,
    pub(super) live_mood: WindowMood,
    pub(super) bpm: f64,
}

pub(super) struct SemanticPlan {
    pub(super) preset: usize,
    pub(super) window: [f32; 2],
    pub(super) mask: u128,
    pub(super) sample_map: Option<Arc<SampleTrackMap>>,
}

impl SemanticPlan {
    pub(super) fn matches(
        &self,
        window: [f32; 2],
        mask: u128,
        sample_map: Option<&Arc<SampleTrackMap>>,
        on_landscape: bool,
    ) -> bool {
        // Keep the destination stable after entering the tunnel.
        if self.window[0] != window[0] || self.mask != mask {
            return false;
        }
        !on_landscape
            || (self.window[1] == window[1]
                && same_sample_map(self.sample_map.as_ref(), sample_map))
    }
}

pub(super) fn same_sample_map(
    a: Option<&Arc<SampleTrackMap>>,
    b: Option<&Arc<SampleTrackMap>>,
) -> bool {
    a.map(Arc::as_ptr) == b.map(Arc::as_ptr)
}

struct Prediction {
    weights: Vec<f32>,
    landscape: Landscape,
    named: Option<usize>,
}

struct WindowScores {
    tag_weights: Vec<f32>,
    mood: WindowMood,
}

impl<'a> SemanticContext<'a> {
    /// Rank full-length scenes separately from travel passages. Only the
    /// user's filter determines the pool. Recently seen landscapes are
    /// temporarily unavailable without changing the scope of the tour.
    pub(super) fn pick_destination(
        &self,
        [start_bar, end_bar]: [f32; 2],
        excluded_mask: u128,
        mixed: bool,
        recent: &[usize],
        narrative_next: usize,
    ) -> usize {
        let places: &[usize] = if mixed { &voyage::DESTINATIONS } else { &[] };
        let candidates: Vec<usize> = LANDSCAPE_CYCLE
            .iter()
            .chain(places)
            .copied()
            .filter(|&id| {
                !is_excluded(excluded_mask, id) && !is_excluded(excluded_mask, voyage::host(id))
            })
            .collect();
        if candidates.len() <= 1 {
            let only = candidates.first().copied().unwrap_or(narrative_next);
            #[cfg(test)]
            if let Some(recorder) = &self.catalog.replay {
                recorder.forced(
                    [start_bar, end_bar],
                    recent,
                    excluded_mask,
                    mixed,
                    only,
                    narrative_next,
                );
            }
            return only;
        }
        let scores = self.score_window(start_bar, end_bar);
        #[cfg(test)]
        let (scores, mut trace) = replay::begin(
            self,
            [start_bar, end_bar],
            scores,
            recent,
            excluded_mask,
            mixed,
            narrative_next,
        );
        let prediction = self.predict(&scores, start_bar, end_bar);
        let mut best_id = narrative_next;
        let mut best_score = f32::NEG_INFINITY;
        for id in candidates {
            if Some(&id) == recent.last() {
                continue;
            }
            let total = self.score_candidate(id, &prediction, recent, narrative_next);
            #[cfg(test)]
            trace.candidate(id, total);
            if total > best_score {
                best_score = total;
                best_id = id;
            }
        }
        #[cfg(test)]
        trace.finish(best_id);
        best_id
    }

    pub(super) fn audio_revision(&self) -> usize {
        self.sample_map
            .map_or(0, |map| map.director_audio_revision())
    }

    pub(super) fn next_cue(&self, start: f32, end: f32) -> Option<f32> {
        let tick = self
            .sample_map?
            .next_director_cue(ticks_at_bar(start), ticks_at_bar(end))?;
        Some(tick as f32 / TICKS_PER_BAR as f32)
    }

    pub(super) fn measured_direction(&self, energy: f32) -> Option<Direction> {
        (energy.is_finite() && self.bpm.is_finite() && self.bpm > 0.0)
            .then(|| Direction::predict(energy, self.bpm))
    }

    pub(super) fn direction(&self, start_bar: f32, end_bar: f32) -> Option<Direction> {
        self.measured_direction(self.score_window(start_bar, end_bar).mood.energy)
    }

    fn predict(&self, scores: &WindowScores, start: f32, end: f32) -> Prediction {
        let mut tags = [0.0; 18];
        let mut weights = Vec::with_capacity(scores.tag_weights.len());
        for ((&w, &scale), &index) in scores
            .tag_weights
            .iter()
            .zip(&self.catalog.tag_scales)
            .zip(&self.catalog.model_tags)
        {
            let value = w.max(0.0).ln_1p() * scale;
            if let Some(i) = index {
                tags[i] = value;
            }
            weights.push(value);
        }
        let sound = self
            .sample_map
            .map_or_else(SoundEvidence::default, |map| arrival_sound(map, start, end));
        let start_tick = ticks_at_bar(start);
        let end_tick = ticks_at_bar(end).max(start_tick.saturating_add(1));
        let section = self.section_contrast(start_tick, end_tick);
        let landscape = Landscape::predict(
            scores.mood.energy,
            scores.mood.brightness,
            tags,
            sound,
            section,
        );
        for (weight, index) in weights.iter_mut().zip(&self.catalog.model_tags) {
            if let Some(i) = index {
                *weight = landscape.tag(*i);
            }
        }
        // A bookmark that names a scene distinguishes otherwise similar profiles.
        // Only eligible scenes take part, even when the name matches exactly.
        let named = section_name_at(self.active_sections(), ticks_at_bar(start)).and_then(|name| {
            PRESETS
                .iter()
                .position(|p| p.name.eq_ignore_ascii_case(name.trim()))
        });
        Prediction {
            weights,
            landscape,
            named,
        }
    }

    /// Compute once per planned window, never in the per-frame gate lookup.
    pub(super) fn affinities<const N: usize>(
        &self,
        ids: &[usize; N],
        [start, end]: [f32; 2],
    ) -> [f32; N] {
        let prediction = self.predict(&self.score_window(start, end), start, end);
        ids.map(|id| self.profile_score(id, &prediction))
    }

    fn profile_score(&self, preset: usize, prediction: &Prediction) -> f32 {
        self.catalog.scene_profile(preset).map_or(0.0, |profile| {
            let tags = profile
                .tags
                .iter()
                .map(|&i| prediction.weights[i])
                .sum::<f32>();
            let name_match = if prediction.named == Some(preset) {
                SECTION_TAG_WEIGHT
            } else {
                0.0
            };
            name_match
                + tags / (profile.tags.len().max(1) as f32).sqrt()
                + prediction
                    .landscape
                    .appearance(profile.energy, profile.brightness)
        })
    }

    fn score_candidate(
        &self,
        preset: usize,
        prediction: &Prediction,
        recent: &[usize],
        narrative_next: usize,
    ) -> f32 {
        let score = self.profile_score(preset, prediction);
        let recency = recency_penalty(preset, recent);
        let tiebreak = if preset == narrative_next {
            NARRATIVE_TIEBREAK
        } else {
            0.0
        };
        score - recency + tiebreak
    }

    fn active_sections(&self) -> &[Section] {
        if !self.sections.is_empty() {
            self.sections
        } else {
            self.sample_map.map_or(&[][..], |m| m.sections.as_ref())
        }
    }

    // A long hold can cross a bookmark. Only count the part of the window
    // covered by each label. Sample and pack names cannot label a section.
    fn section_contrast(&self, start: u32, end: u32) -> [f32; 2] {
        let mut contrast = [0.0; 2];
        let sections = self.active_sections();
        let first = sections
            .partition_point(|s| s.start_tick <= start)
            .saturating_sub(1);
        for (i, section) in sections.iter().enumerate().skip(first) {
            if section.start_tick >= end {
                break;
            }
            let stop = sections.get(i + 1).map_or(end, |s| s.start_tick.min(end));
            let span = stop.saturating_sub(section.start_tick.max(start));
            if let Some(role) = self.catalog.section_role(&section.name) {
                contrast[role] += span as f32 / end.saturating_sub(start).max(1) as f32;
            }
        }
        contrast
    }

    pub(super) fn next_bookmark_after(&self, bar: f32) -> Option<f32> {
        let sections = self.active_sections();
        let tick = ticks_at_bar(bar);
        let index = sections.partition_point(|section| section.start_tick <= tick);
        sections
            .get(index)
            .map(|section| section.start_tick as f32 / TICKS_PER_BAR as f32)
    }

    fn song_title(&self) -> Option<&str> {
        self.sample_map
            .map(|m| m.title.trim())
            .filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case("untitled"))
    }

    fn score_window(&self, start_bar: f32, end_bar: f32) -> WindowScores {
        let mut tag_weights = vec![0.0_f32; self.catalog.tag_scales.len()];
        let start_tick = ticks_at_bar(start_bar);
        let end_tick = ticks_at_bar(end_bar).max(start_tick.saturating_add(1));
        if let Some(title) = self.song_title() {
            add_text_tags(self.catalog, title, SONG_TITLE_WEIGHT, &mut tag_weights);
        }
        if let Some(name) = section_name_at(self.active_sections(), start_tick) {
            add_text_tags(self.catalog, name, SECTION_TAG_WEIGHT, &mut tag_weights);
        }
        let density_mood = self
            .sample_map
            .map(|map| accumulate_clips(self.catalog, map, start_tick, end_tick, &mut tag_weights));
        let mood = self
            .audio_bars
            .and_then(|bars| average_bar_mood(bars, start_bar, end_bar))
            .or(density_mood.flatten())
            .unwrap_or(self.live_mood);
        WindowScores { tag_weights, mood }
    }
}

fn arrival_sound(map: &SampleTrackMap, start: f32, end: f32) -> SoundEvidence {
    // Measure the change at the arrival. If a new sound comes in over
    // another ambience, give the new sound more influence on the picture.
    let mut ongoing = [0.0_f32; 3];
    let mut entering = [0.0_f32; 3];
    let mut music = [0.; 5];
    let mut total = 0.0;
    let until = end.min(start + 4.0);
    for (crop, coverage, new) in map.director_events(ticks_at_bar(start), ticks_at_bar(until)) {
        let group = if new { &mut entering } else { &mut ongoing };
        for (value, p) in group.iter_mut().zip(crop.events) {
            *value = value.max(p * p * coverage.sqrt());
        }
        let weight = coverage * (1.0 - crop.events.iter().sum::<f32>()).max(0.0);
        for (value, p) in music.iter_mut().zip(crop.music) {
            *value += weight * p;
        }
        total += weight;
    }
    let onset = entering.into_iter().fold(0.0, f32::max);
    let events = std::array::from_fn(|i| entering[i].max(ongoing[i] * (1.0 - onset * onset)));
    let strength = events.into_iter().fold(0.0, f32::max);
    SoundEvidence {
        events,
        music: music.map(|p| p * (1.0 - strength) / total.max(0.5)),
    }
}

fn tag_scale_for(name: &str) -> f32 {
    if matches!(name, "calm" | "mist" | "melancholy" | "epic" | "drive") {
        MOOD_TAG_SCALE
    } else {
        1.0
    }
}

fn is_negation(token: &str) -> bool {
    matches!(token, "no" | "without")
}

fn ticks_at_bar(bar: f32) -> u32 {
    (bar * TICKS_PER_BAR as f32).round() as u32
}

fn hit_multiplier(hits: u32) -> f32 {
    1.0 + 0.35 * hits.saturating_sub(1).min(4) as f32
}

pub(super) fn recency_penalty(preset: usize, recent: &[usize]) -> f32 {
    recent
        .iter()
        .rev()
        .position(|&id| id == preset)
        .map_or(0.0, |age| RECENCY_PENALTY_BASE / (age as f32 + 1.0))
}

fn section_name_at(sections: &[Section], tick: u32) -> Option<&str> {
    let idx = sections
        .partition_point(|section| section.start_tick <= tick)
        .checked_sub(1)?;
    Some(sections[idx].name.as_str())
}

fn add_text_tags(catalog: &SceneTagCatalog, text: &str, weight: f32, out: &mut [f32]) {
    let mut matched = HashMap::new();
    catalog.match_text(text, &mut matched);
    for (id, hits) in matched {
        if let Some(slot) = out.get_mut(id) {
            *slot += weight * hit_multiplier(hits);
        }
    }
}

fn accumulate_clips(
    catalog: &SceneTagCatalog,
    map: &SampleTrackMap,
    start_tick: u32,
    end_tick: u32,
    out: &mut [f32],
) -> Option<WindowMood> {
    let window_len = end_tick.saturating_sub(start_tick).max(1) as f32;
    let mut active_tracks = 0.0_f32;
    let mut bright_tracks = 0.0_f32;
    let mut has_rhythm = false;
    for (track_idx, clips) in map.tracks.iter().enumerate() {
        if !map.audible.get(track_idx).copied().unwrap_or(false) {
            continue;
        }
        let coverage = track_window_coverage(catalog, clips, start_tick, end_tick, window_len, out);
        if coverage > 0.0 {
            active_tracks += coverage;
            has_rhythm |= any_overlapping(clips, start_tick, end_tick, is_rhythm_clip);
            if any_overlapping(clips, start_tick, end_tick, is_bright_clip) {
                bright_tracks += coverage;
            }
        }
    }
    density_window_mood(active_tracks, bright_tracks, has_rhythm)
}

fn any_overlapping(
    clips: &[SampleClipTag],
    start_tick: u32,
    end_tick: u32,
    pred: fn(&SampleClipTag) -> bool,
) -> bool {
    clips
        .iter()
        .any(|clip| pred(clip) && overlaps(clip, start_tick, end_tick))
}

fn density_window_mood(
    active_tracks: f32,
    bright_tracks: f32,
    has_rhythm: bool,
) -> Option<WindowMood> {
    if active_tracks <= 0.0 {
        return None;
    }
    let density = (active_tracks / 6.0).clamp(0.0, 1.0);
    let energy = (density * 0.72 + if has_rhythm { 0.28 } else { 0.0 }).clamp(0.0, 1.0);
    let brightness =
        (0.30 + 0.55 * (bright_tracks / active_tracks).clamp(0.0, 1.0)).clamp(0.0, 1.0);
    Some(WindowMood { energy, brightness })
}

fn track_window_coverage(
    catalog: &SceneTagCatalog,
    clips: &[SampleClipTag],
    start_tick: u32,
    end_tick: u32,
    window_len: f32,
    out: &mut [f32],
) -> f32 {
    let mut total_cov = 0.0_f32;
    let mut per_tag: HashMap<usize, (f32, u32)> = HashMap::new();
    for clip in clips {
        let ov_start = clip.start_tick.max(start_tick);
        let ov_end = clip.end_tick.min(end_tick);
        if ov_end <= ov_start {
            continue;
        }
        let cov = ((ov_end - ov_start) as f32 / window_len).clamp(0.0, 1.0);
        total_cov = (total_cov + cov).min(1.0);
        let role_scale = if is_rhythm_clip(clip) {
            DRUM_BASS_WEIGHT
        } else {
            1.0
        };
        accumulate_clip_tags(catalog, clip, cov * role_scale, &mut per_tag);
    }
    for (id, (cov_sum, max_hits)) in per_tag {
        if let Some(slot) = out.get_mut(id) {
            *slot += cov_sum.min(1.0) * hit_multiplier(max_hits);
        }
    }
    total_cov
}

fn accumulate_clip_tags(
    catalog: &SceneTagCatalog,
    clip: &SampleClipTag,
    weighted_cov: f32,
    per_tag: &mut HashMap<usize, (f32, u32)>,
) {
    let mut matched = HashMap::new();
    catalog.match_text(&clip.name, &mut matched);
    catalog.match_text(&clip.group, &mut matched);
    catalog.match_text(&clip.pack, &mut matched);
    for (id, hits) in matched {
        let entry = per_tag.entry(id).or_insert((0.0, 0));
        entry.0 += weighted_cov;
        entry.1 = entry.1.max(hits);
    }
}

fn overlaps(clip: &SampleClipTag, start_tick: u32, end_tick: u32) -> bool {
    clip.start_tick < end_tick && clip.end_tick > start_tick
}

fn is_rhythm_clip(clip: &SampleClipTag) -> bool {
    matches!(clip.category, ['D', 'R'] | ['B', 'A'])
}

fn is_bright_clip(clip: &SampleClipTag) -> bool {
    matches!(
        clip.category,
        ['L', 'D'] | ['A', 'R'] | ['P', 'L'] | ['S', 'Q'] | ['V', 'O']
    )
}

fn average_bar_mood(bars: &[WindowMood], start_bar: f32, end_bar: f32) -> Option<WindowMood> {
    let lo = start_bar.floor() as usize;
    if lo >= bars.len() {
        return None;
    }
    let hi = (end_bar.ceil() as usize).clamp(lo + 1, bars.len());
    let slice = &bars[lo..hi];
    let count = slice.len() as f32;
    let energy = slice.iter().map(|m| m.energy).sum::<f32>() / count;
    let brightness = slice.iter().map(|m| m.brightness).sum::<f32>() / count;
    Some(WindowMood { energy, brightness })
}

#[cfg(test)]
#[path = "semantic_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "semantic_replay_tests.rs"]
mod replay;
