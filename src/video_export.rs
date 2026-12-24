//! Offline, frame-accurate Visualizer video export through `ffmpeg`.
//!
//! Prepares deterministic per-frame `BandFeatures` from either an external WAV
//! file or the song's rendered mix, and streams top-down BT.709 NV12 frames over
//! a bounded recycled-buffer pipe into `ffmpeg` for H.264 + AAC muxing.

mod encoder;
#[cfg(test)]
mod tests;

pub use encoder::{VideoEncoder, ffmpeg_args};

use crate::{
    analysis::{BandAnalyzer, BandFeatures, BeatClock},
    audio::{self, Mix, Pcm},
    engine::{Project, Section, TICKS_PER_BAR},
    fx::FxBuses,
    library::Library,
    master::MasterChain,
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread::{self, JoinHandle},
};

const MIN_DIM: u32 = 64;
const MAX_WIDTH: u32 = 3840;
const MAX_HEIGHT: u32 = 2160;
const MAX_FPS: u32 = 120;
const ANALYZE_CHUNK_FRAMES: usize = 4096;

/// Output video geometry, frame rate, and audio source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoExportConfig {
    pub output: PathBuf,
    pub audio: Option<PathBuf>,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

impl VideoExportConfig {
    /// Validate output geometry, frame rate, and paths before starting work.
    pub fn validate(&self) -> Result<(), String> {
        validate_dimensions(self.width, self.height)?;
        validate_fps(self.fps)?;
        validate_output_path(&self.output)?;
        validate_mp4_path(&self.output)?;
        crate::atomic_file::destination_path(&self.output)?;
        validate_optional_audio(&self.output, self.audio.as_deref())
    }

    /// One luma byte per pixel followed by one U,V pair per 2×2 block.
    pub fn frame_bytes(&self) -> usize {
        let pixels = self.width as usize * self.height as usize;
        pixels + pixels / 2
    }

    /// Whether an entry already exists at the output path, including a broken link.
    pub fn output_exists(&self) -> bool {
        self.output.symlink_metadata().is_ok()
    }
}

fn validate_fps(fps: u32) -> Result<(), String> {
    if (1..=MAX_FPS).contains(&fps) {
        Ok(())
    } else {
        Err(format!("Video frame rate must be between 1 and {MAX_FPS}."))
    }
}

fn validate_mp4_path(output: &Path) -> Result<(), String> {
    if output
        .extension()
        .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("mp4"))
    {
        Ok(())
    } else {
        Err("The output video file must use the .mp4 extension.".into())
    }
}

fn reject_audio_output_alias(output: &Path, audio: &Path) -> Result<(), String> {
    let output_path = crate::atomic_file::destination_path(output)?;
    let audio_path = std::fs::canonicalize(audio).map_err(crate::atomic_file::error_text)?;
    #[cfg(windows)]
    let (output_path, audio_path) = (
        output_path.to_string_lossy().to_lowercase(),
        audio_path.to_string_lossy().to_lowercase(),
    );
    if output_path == audio_path {
        Err("The output video path must differ from the audio file path.".into())
    } else {
        Ok(())
    }
}

fn validate_optional_audio(output: &Path, audio: Option<&Path>) -> Result<(), String> {
    audio.map_or(Ok(()), |audio| {
        validate_audio_path(audio)?;
        reject_audio_output_alias(output, audio)
    })
}

fn validate_dimensions(width: u32, height: u32) -> Result<(), String> {
    let valid_size =
        (MIN_DIM..=MAX_WIDTH).contains(&width) && (MIN_DIM..=MAX_HEIGHT).contains(&height);
    if !valid_size || !width.is_multiple_of(2) || !height.is_multiple_of(2) {
        return Err(format!(
            "Video size must be even and within {MIN_DIM}..={MAX_WIDTH} x \
             {MIN_DIM}..={MAX_HEIGHT}."
        ));
    }
    Ok(())
}

fn validate_output_path(output: &Path) -> Result<(), String> {
    if output.file_name().is_none() {
        return Err("Give an output video file path.".into());
    }
    if let Some(parent) = output.parent()
        && !parent.as_os_str().is_empty()
        && !parent.is_dir()
    {
        return Err(format!(
            "Output folder does not exist: {}",
            parent.display()
        ));
    }
    Ok(())
}

fn validate_audio_path(audio: &Path) -> Result<(), String> {
    if !audio.is_file() {
        return Err(format!("Audio file does not exist: {}", audio.display()));
    }
    Ok(())
}

/// Prepared per-frame audio features, musical clock metadata, and live encoder.
pub struct VideoAudioPlan {
    pub config: VideoExportConfig,
    pub frames: Vec<BandFeatures>,
    pub bpm: f64,
    pub sections: Vec<Section>,
    pub song_end_bar: f32,
    pub opening_fade_bars: f32,
    pub closing_fade_bars: f32,
    pub encoder: VideoEncoder,
    pub(crate) external_events: Option<ExternalEvents>,
}

impl VideoAudioPlan {
    /// Musical beat and bar position at video frame `frame_index`.
    pub fn beat_at(&self, frame_index: usize) -> BeatClock {
        beat_at_frame(frame_index, self.config.fps, self.bpm, &self.sections).with_song_bounds(
            Some(self.song_end_bar),
            self.opening_fade_bars,
            self.closing_fade_bars,
        )
    }

    pub fn total_frames(&self) -> usize {
        self.frames.len()
    }
}

/// Compute the deterministic `BeatClock` for `frame_index` at `fps` and `bpm`.
pub fn beat_at_frame(frame_index: usize, fps: u32, bpm: f64, sections: &[Section]) -> BeatClock {
    let t_sec = frame_index as f64 / f64::from(fps.max(1));
    let ticks = t_sec * (bpm / 240.0) * f64::from(TICKS_PER_BAR);
    BeatClock::from_ticks(ticks, bpm, sections)
}

/// Analyze `pcm` with the Visualizer's time-domain band filters and STFT strip,
/// returning one `BandFeatures` snapshot per video frame at `fps`.
pub fn analyze_pcm_frames(pcm: &Pcm, fps: u32) -> Vec<BandFeatures> {
    analyze_pcm_frames_cancellable(pcm, fps, &AtomicBool::new(false))
        .expect("uncancellable analysis")
}

fn analyze_pcm_frames_cancellable(
    pcm: &Pcm,
    fps: u32,
    cancel: &AtomicBool,
) -> Result<Vec<BandFeatures>, String> {
    analyze_pcm_frames_until(pcm, fps, || cancel.load(Ordering::Acquire))
}

fn analyze_pcm_frames_until(
    pcm: &Pcm,
    fps: u32,
    cancelled: impl Fn() -> bool,
) -> Result<Vec<BandFeatures>, String> {
    if cancelled() {
        return Err("Video export cancelled.".into());
    }
    let channels = usize::from(pcm.channels.max(1));
    let total_audio = pcm.samples.len() / channels;
    // Keep sample positions on the source's actual timeline.
    let rate = pcm.sample_rate.max(1);
    let fps = u128::from(fps.max(1));
    let rate_wide = u128::from(rate);
    let video_frames = (total_audio as u128 * fps).div_ceil(rate_wide);
    let total_video = video_frames.max(1) as usize;
    let mut analyzer = BandAnalyzer::new(rate);
    let mut frames = Vec::with_capacity(total_video);
    let mut cursor = 0;
    for frame in 0..total_video {
        // Integer division keeps a midpoint on a block boundary exact. The
        // analyzer retains partial blocks and exposes only the last complete one.
        let midpoint = (2 * frame as u128 + 1) * rate_wide / (2 * fps);
        let end = midpoint.min(total_audio as u128) as usize;
        let samples = &pcm.samples[cursor * channels..end * channels];
        for chunk in samples.chunks(ANALYZE_CHUNK_FRAMES * channels) {
            if cancelled() {
                return Err("Video export cancelled.".into());
            }
            cursor += chunk.len() / channels;
            analyzer.push_interleaved(chunk, channels, cursor as u64);
        }
        frames.push(analyzer.latest().clone());
    }
    Ok(frames)
}

fn pcm_duration_bars(pcm: &Pcm, bpm: f64) -> f32 {
    let channels = usize::from(pcm.channels.max(1));
    let audio_frames = pcm.samples.len() / channels;
    let audio_seconds = audio_frames as f64 / f64::from(pcm.sample_rate.max(1));
    (audio_seconds * (bpm / 240.0)) as f32
}

/// Asynchronous preparation handle for audio analysis and encoder startup.
pub struct VideoExportPrep {
    receiver: Option<Receiver<Result<VideoAudioPlan, String>>>,
    cancel: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl VideoExportPrep {
    pub fn try_take(&mut self) -> Option<Result<VideoAudioPlan, String>> {
        match self.receiver.as_ref()?.try_recv() {
            Ok(result) => {
                if let Some(handle) = self.thread.take() {
                    let _ = handle.join();
                }
                Some(result)
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                if let Some(handle) = self.thread.take() {
                    let _ = handle.join();
                }
                Some(Err("Video export preparation stopped unexpectedly.".into()))
            }
        }
    }

    /// Ask the worker to stop and release it if it is waiting to deliver a plan.
    pub fn request_cancel(&mut self) {
        self.cancel.store(true, Ordering::Release);
        self.receiver = None;
    }

    /// Return true once the cancelled worker has finished its cleanup.
    pub fn poll_cancelled(&mut self) -> bool {
        if self.receiver.is_some() || self.thread.as_ref().is_some_and(|job| !job.is_finished()) {
            return false;
        }
        if let Some(job) = self.thread.take() {
            let _ = job.join();
        }
        true
    }

    /// Cancel preparation and wait for cleanup during application shutdown.
    pub fn cancel_and_wait(&mut self) {
        self.request_cancel();
        if let Some(job) = self.thread.take() {
            let _ = job.join();
        }
    }
}

impl Drop for VideoExportPrep {
    fn drop(&mut self) {
        self.request_cancel();
    }
}

/// A half-open tick span and its sound evidence.
pub(crate) type ExternalEvents = Vec<([u32; 2], crate::analysis::SoundEvidence)>;
pub(crate) type ExternalAnalysis =
    Box<dyn FnOnce(&Pcm, f64, &AtomicBool) -> Result<ExternalEvents, String> + Send>;

/// Source needed to prepare audio on the background thread.
pub(crate) enum AudioSource {
    ExternalWav {
        path: PathBuf,
        analyze: Option<ExternalAnalysis>,
    },
    ProjectMix(Box<ProjectMixSource>),
}

/// Snapshot of a project needed to render its mix offline.
pub(crate) struct ProjectMixSource {
    pub(crate) rendered: Option<Arc<Mix>>,
    pub(crate) project: Project,
    pub(crate) library: Arc<Library>,
    pub(crate) master: MasterChain,
    pub(crate) fx: FxBuses,
}

/// Spawn a background worker that prepares audio, analyzes bands, and starts `ffmpeg`.
pub(crate) fn start_preparation(
    config: VideoExportConfig,
    bpm: f64,
    sections: Vec<Section>,
    source: AudioSource,
    replace_existing: bool,
) -> Result<VideoExportPrep, String> {
    config.validate()?;
    // Deliver the plan directly to its caller. If preparation is cancelled,
    // an undelivered encoder is dropped on this worker, away from the UI.
    let (sender, receiver) = mpsc::sync_channel(0);
    let cancel = Arc::new(AtomicBool::new(false));
    let worker_cancel = Arc::clone(&cancel);
    let thread = thread::Builder::new()
        .name("mixjam-video-prep".into())
        .spawn(move || {
            let result = prepare_plan(
                config,
                bpm,
                sections,
                source,
                replace_existing,
                &worker_cancel,
            );
            let _ = sender.send(result);
        })
        .map_err(|error| format!("Cannot start video export preparation: {error}"))?;
    Ok(VideoExportPrep {
        receiver: Some(receiver),
        cancel,
        thread: Some(thread),
    })
}

fn prepare_plan(
    config: VideoExportConfig,
    bpm: f64,
    sections: Vec<Section>,
    mut source: AudioSource,
    replace_existing: bool,
    cancel: &AtomicBool,
) -> Result<VideoAudioPlan, String> {
    if cancel.load(Ordering::Acquire) {
        return Err("Video export cancelled.".into());
    }
    let (opening_fade_bars, closing_fade_bars) = source_fade_bars(&source);
    let analyze = source.take_external_analysis();
    let (pcm, mux_audio, temp_wav) = load_or_render_audio(&config.output, source, cancel)?;
    if cancel.load(Ordering::Acquire) {
        encoder::remove_if_exists(temp_wav.as_deref());
        return Err("Video export cancelled.".into());
    }
    let song_end_bar = pcm_duration_bars(&pcm, bpm);
    let (frames, external_events) = if let Some(director) = analyze {
        // A directed recording always uses the supplied WAV, so it has no temporary mix.
        let (frames, events) = analyze_directed_recording(&pcm, config.fps, bpm, director, cancel)?;
        (frames, Some(events))
    } else {
        let frames = cleanup_temp_on_err(
            analyze_pcm_frames_cancellable(&pcm, config.fps, cancel),
            temp_wav.as_deref(),
        )?;
        (frames, None)
    };
    drop(pcm);
    let encoder = cleanup_temp_on_err(
        VideoEncoder::start(
            &config,
            &mux_audio,
            temp_wav.clone(),
            replace_existing,
            cancel,
        ),
        temp_wav.as_deref(),
    )?;
    Ok(VideoAudioPlan {
        config,
        frames,
        external_events,
        bpm,
        sections,
        song_end_bar,
        opening_fade_bars,
        closing_fade_bars,
        encoder,
    })
}

struct StopGuard<'a> {
    flag: &'a AtomicBool,
    armed: bool,
}

impl Drop for StopGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.flag.store(true, Ordering::Release);
        }
    }
}

fn analyze_directed_recording(
    pcm: &Pcm,
    fps: u32,
    bpm: f64,
    director: ExternalAnalysis,
    cancel: &AtomicBool,
) -> Result<(Vec<BandFeatures>, ExternalEvents), String> {
    let stop = AtomicBool::new(false);
    let cancelled = || cancel.load(Ordering::Acquire) || stop.load(Ordering::Acquire);
    // Both analyses read the same recording. The scope joins the band worker
    // before preparation releases the PCM, including on cancellation or error.
    thread::scope(|scope| {
        let worker = thread::Builder::new()
            .name("mixjam-video-bands".into())
            .spawn_scoped(scope, || analyze_pcm_frames_until(pcm, fps, cancelled));
        let mut guard = StopGuard {
            flag: &stop,
            armed: true,
        };
        let events = director(pcm, bpm, cancel)?;
        guard.armed = false;
        let frames = join_band_worker(worker, pcm, fps, cancelled)?;
        Ok((frames, events))
    })
}

fn join_band_worker(
    worker: std::io::Result<thread::ScopedJoinHandle<'_, Result<Vec<BandFeatures>, String>>>,
    pcm: &Pcm,
    fps: u32,
    cancelled: impl Fn() -> bool,
) -> Result<Vec<BandFeatures>, String> {
    match worker {
        Ok(worker) => worker
            .join()
            .map_err(|_| "Video band analysis stopped.".to_string())?,
        Err(_) => analyze_pcm_frames_until(pcm, fps, cancelled),
    }
}

impl AudioSource {
    fn take_external_analysis(&mut self) -> Option<ExternalAnalysis> {
        match self {
            Self::ExternalWav { analyze, .. } => analyze.take(),
            Self::ProjectMix(_) => None,
        }
    }
}

fn source_fade_bars(source: &AudioSource) -> (f32, f32) {
    match source {
        AudioSource::ExternalWav { .. } => (0.0, 0.0),
        AudioSource::ProjectMix(mix) => (
            mix.project.opening_fade_bars(),
            mix.project.closing_fade_bars(),
        ),
    }
}

fn cleanup_temp_on_err<T>(result: Result<T, String>, temp_wav: Option<&Path>) -> Result<T, String> {
    if result.is_err() {
        encoder::remove_if_exists(temp_wav);
    }
    result
}

fn load_or_render_audio(
    output: &Path,
    source: AudioSource,
    cancel: &AtomicBool,
) -> Result<(Pcm, PathBuf, Option<PathBuf>), String> {
    match source {
        AudioSource::ExternalWav { path, .. } => {
            let pcm = audio::read_wav(&path)?;
            Ok((pcm, path, None))
        }
        AudioSource::ProjectMix(mix_source) => render_project_mix(output, *mix_source, cancel),
    }
}

fn render_project_mix(
    output: &Path,
    source: ProjectMixSource,
    cancel: &AtomicBool,
) -> Result<(Pcm, PathBuf, Option<PathBuf>), String> {
    let ProjectMixSource {
        rendered,
        project,
        library,
        master,
        fx,
    } = source;
    let mix = match rendered {
        Some(mix) => mix,
        None => Arc::new(audio::prepare_project(&project, &library)?),
    };
    if cancel.load(Ordering::Acquire) {
        return Err("Video export cancelled.".into());
    }
    let pcm = mix.to_pcm(&master, &fx)?;
    if cancel.load(Ordering::Acquire) {
        return Err("Video export cancelled.".into());
    }
    let temp = write_temp_audio(output, &pcm)?;
    Ok((pcm, temp.clone(), Some(temp)))
}

fn write_temp_audio(output: &Path, pcm: &Pcm) -> Result<PathBuf, String> {
    let (temp, mut file) = crate::atomic_file::sibling(output, "mixjam-video-audio.wav")?;
    let write_result = pcm
        .validate()
        .and_then(|()| pcm.write_wav_to(&mut file))
        .and_then(|()| file.sync_all().map_err(crate::atomic_file::error_text));
    drop(file);
    if let Err(error) = write_result {
        encoder::remove_if_exists(Some(&temp));
        return Err(error);
    }
    Ok(temp)
}
