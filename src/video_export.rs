//! Offline, frame-accurate Visualizer video export through `ffmpeg`.
//!
//! Prepares deterministic per-frame `BandFeatures` from either an external WAV
//! file or the song's rendered mix, and streams raw top-down RGBA frames over
//! a bounded recycled-buffer pipe into `ffmpeg` for H.264 + AAC muxing.

use crate::{
    analysis::{BandAnalyzer, BandFeatures, BeatClock},
    audio::{self, Mix, Pcm},
    engine::{Project, Section, TICKS_PER_BAR},
    fx::FxBuses,
    library::Library,
    master::MasterChain,
};
use std::{
    ffi::OsString,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, Sender, SyncSender},
    },
    thread::{self, JoinHandle},
};

const MIN_DIM: u32 = 64;
const MAX_WIDTH: u32 = 7680;
const MAX_HEIGHT: u32 = 4320;
const MAX_FPS: u32 = 120;
const ANALYZE_CHUNK_FRAMES: usize = 4096;
const PIPE_QUEUE_DEPTH: usize = 4;
const BT709_FILTER: &str = "scale=in_range=full:out_color_matrix=bt709:out_range=tv,\
format=yuv420p,\
setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv";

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

    pub fn frame_bytes(&self) -> usize {
        self.width as usize * self.height as usize * 4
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
    let channels = usize::from(pcm.channels.max(1));
    let total_audio = pcm.samples.len() / channels;
    // Keep sample positions on the source's actual timeline.
    let rate = pcm.sample_rate.max(1);
    let fps = fps.max(1);
    let timeline = build_band_timeline(pcm, channels, rate);
    let rate_wide = u128::from(rate);
    let video_frames = (total_audio as u128 * u128::from(fps)).div_ceil(rate_wide);
    let total_video = video_frames.max(1) as usize;
    sample_timeline(&timeline, total_video, rate, fps)
}

fn pcm_duration_bars(pcm: &Pcm, bpm: f64) -> f32 {
    let channels = usize::from(pcm.channels.max(1));
    let audio_frames = pcm.samples.len() / channels;
    let audio_seconds = audio_frames as f64 / f64::from(pcm.sample_rate.max(1));
    (audio_seconds * (bpm / 240.0)) as f32
}

fn build_band_timeline(pcm: &Pcm, channels: usize, rate: u32) -> Vec<(u64, BandFeatures)> {
    let mut analyzer = BandAnalyzer::new(rate);
    let chunk_samples = ANALYZE_CHUNK_FRAMES * channels;
    let mut timeline = Vec::new();
    let mut done_frames = 0_u64;
    for chunk in pcm.samples.chunks(chunk_samples) {
        let frames = (chunk.len() / channels) as u64;
        done_frames += frames;
        analyzer.push_interleaved(chunk, channels, done_frames);
        timeline.extend_from_slice(analyzer.stamped());
    }
    timeline
}

fn sample_timeline(
    timeline: &[(u64, BandFeatures)],
    total_video: usize,
    rate: u32,
    fps: u32,
) -> Vec<BandFeatures> {
    let mut out = Vec::with_capacity(total_video);
    let mut cursor = 0_usize;
    let samples_per_frame = f64::from(rate) / f64::from(fps);
    for frame in 0..total_video {
        let target = ((frame as f64 + 0.5) * samples_per_frame) as u64;
        while cursor + 1 < timeline.len() && timeline[cursor + 1].0 <= target {
            cursor += 1;
        }
        let features = timeline
            .get(cursor)
            .filter(|(end, _)| *end <= target)
            .map_or_else(BandFeatures::default, |(_, features)| features.clone());
        out.push(features);
    }
    out
}

/// Asynchronous preparation handle for audio analysis and encoder startup.
pub struct VideoExportPrep {
    receiver: Receiver<Result<VideoAudioPlan, String>>,
    thread: Option<JoinHandle<()>>,
}

impl VideoExportPrep {
    pub fn try_take(&mut self) -> Option<Result<VideoAudioPlan, String>> {
        match self.receiver.try_recv() {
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
}

impl Drop for VideoExportPrep {
    fn drop(&mut self) {
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

/// Source needed to prepare audio on the background thread.
pub(crate) enum AudioSource {
    ExternalWav(PathBuf),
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
) -> Result<VideoExportPrep, String> {
    config.validate()?;
    let (sender, receiver) = mpsc::channel();
    let thread = thread::Builder::new()
        .name("mixjam-video-prep".into())
        .spawn(move || {
            let result = prepare_plan(config, bpm, sections, source);
            let _ = sender.send(result);
        })
        .map_err(|error| format!("Cannot start video export preparation: {error}"))?;
    Ok(VideoExportPrep {
        receiver,
        thread: Some(thread),
    })
}

fn prepare_plan(
    config: VideoExportConfig,
    bpm: f64,
    sections: Vec<Section>,
    source: AudioSource,
) -> Result<VideoAudioPlan, String> {
    let (opening_fade_bars, closing_fade_bars) = match &source {
        AudioSource::ExternalWav(_) => (0.0, 0.0),
        AudioSource::ProjectMix(mix) => (
            mix.project.opening_fade_bars(),
            mix.project.closing_fade_bars(),
        ),
    };
    let (pcm, mux_audio, temp_wav) = load_or_render_audio(&config.output, source)?;
    let song_end_bar = pcm_duration_bars(&pcm, bpm);
    let frames = analyze_pcm_frames(&pcm, config.fps);
    drop(pcm);
    let encoder = match VideoEncoder::start(&config, &mux_audio, temp_wav.clone()) {
        Ok(encoder) => encoder,
        Err(error) => {
            remove_if_exists(temp_wav.as_deref());
            return Err(error);
        }
    };
    Ok(VideoAudioPlan {
        config,
        frames,
        bpm,
        sections,
        song_end_bar,
        opening_fade_bars,
        closing_fade_bars,
        encoder,
    })
}

fn load_or_render_audio(
    output: &Path,
    source: AudioSource,
) -> Result<(Pcm, PathBuf, Option<PathBuf>), String> {
    match source {
        AudioSource::ExternalWav(path) => {
            let pcm = audio::read_wav(&path)?;
            Ok((pcm, path, None))
        }
        AudioSource::ProjectMix(mix_source) => render_project_mix(output, *mix_source),
    }
}

fn render_project_mix(
    output: &Path,
    source: ProjectMixSource,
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
    let pcm = mix.to_pcm(&master, &fx)?;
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
        remove_if_exists(Some(&temp));
        return Err(error);
    }
    Ok(temp)
}

/// Active `ffmpeg` child process fed over a recycled-buffer frame pipe.
pub struct VideoEncoder {
    frame_bytes: usize,
    tx_full: Option<SyncSender<Vec<u8>>>,
    rx_free: Receiver<Vec<u8>>,
    writer_error: Arc<Mutex<Option<String>>>,
    writer: Option<JoinHandle<()>>,
    stderr: Option<JoinHandle<String>>,
    child: Option<Child>,
    temp_wav: Option<PathBuf>,
    output: PathBuf,
    staging_output: PathBuf,
    finished: bool,
}

impl VideoEncoder {
    fn start(
        config: &VideoExportConfig,
        audio_path: &Path,
        temp_wav: Option<PathBuf>,
    ) -> Result<Self, String> {
        let use_nvenc = probe_nvenc(config.width, config.height);
        let (staging_output, reservation) =
            crate::atomic_file::sibling(&config.output, "mixjam-video.mp4")?;
        drop(reservation);
        let (tx_full, rx_full) = mpsc::sync_channel::<Vec<u8>>(PIPE_QUEUE_DEPTH);
        let (tx_free, rx_free) = mpsc::channel::<Vec<u8>>();
        for _ in 0..PIPE_QUEUE_DEPTH {
            // These buffers are permits: a frame can only be queued after it
            // takes one, so the bounded send below never waits for capacity.
            tx_free.send(vec![0_u8; config.frame_bytes()]).ok();
        }
        let mut encoder = Self {
            frame_bytes: config.frame_bytes(),
            tx_full: Some(tx_full),
            rx_free,
            writer_error: Arc::new(Mutex::new(None)),
            writer: None,
            stderr: None,
            child: None,
            temp_wav,
            output: config.output.clone(),
            staging_output,
            finished: false,
        };
        let mut staged_config = config.clone();
        staged_config.output = encoder.staging_output.clone();
        let args = ffmpeg_args(&staged_config, audio_path, use_nvenc);
        encoder.child = Some(spawn_ffmpeg(&args)?);
        let stdin = encoder
            .child
            .as_mut()
            .and_then(|child| child.stdin.take())
            .ok_or_else(|| "Cannot open ffmpeg stdin pipe.".to_string())?;
        encoder.start_stderr_reader()?;
        encoder.start_writer(stdin, rx_full, tx_free)?;
        Ok(encoder)
    }

    fn start_stderr_reader(&mut self) -> Result<(), String> {
        let stderr = self.child.as_mut().and_then(|child| child.stderr.take());
        let handle = thread::Builder::new()
            .name("mixjam-ffmpeg-stderr".into())
            .spawn(move || read_stderr(stderr))
            .map_err(|error| format!("Cannot start ffmpeg stderr reader: {error}"))?;
        self.stderr = Some(handle);
        Ok(())
    }

    fn start_writer(
        &mut self,
        stdin: std::process::ChildStdin,
        rx_full: Receiver<Vec<u8>>,
        tx_free: Sender<Vec<u8>>,
    ) -> Result<(), String> {
        let err_slot = Arc::clone(&self.writer_error);
        let handle = thread::Builder::new()
            .name("mixjam-ffmpeg-writer".into())
            .spawn(move || run_writer(stdin, rx_full, tx_free, err_slot))
            .map_err(|error| format!("Cannot start video writer thread: {error}"))?;
        self.writer = Some(handle);
        Ok(())
    }

    /// Acquire a recycled frame buffer permit without waiting.
    pub fn try_take_buffer(&self) -> Result<Option<Vec<u8>>, String> {
        if let Some(error) = self.writer_failure() {
            return Err(error);
        }
        match self.rx_free.try_recv() {
            Ok(buffer) => Ok(Some(buffer)),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => Err(self
                .writer_failure()
                .unwrap_or_else(|| "Video frame writer stopped unexpectedly.".into())),
        }
    }

    /// Queue one raw top-down RGBA frame for encoding.
    pub fn send_frame(&self, frame: Vec<u8>) -> Result<(), String> {
        check_frame_len(frame.len(), self.frame_bytes)?;
        if let Some(error) = self.writer_failure() {
            return Err(error);
        }
        let sender = self
            .tx_full
            .as_ref()
            .ok_or_else(|| "Video encoder is already closed.".to_string())?;
        enqueue_frame(sender, frame, self.writer_failure())
    }

    fn writer_failure(&self) -> Option<String> {
        self.writer_error
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
    }

    /// Flush the pipe, wait for `ffmpeg` to finalize the container, and clean up.
    pub fn finish(mut self) -> Result<(), String> {
        self.tx_full.take();
        join_opt(&mut self.writer);
        let status = self
            .child
            .take()
            .ok_or_else(|| "ffmpeg process handle is missing.".to_string())?
            .wait()
            .map_err(|error| format!("Cannot wait for ffmpeg: {error}"))?;
        let stderr = self
            .stderr
            .take()
            .and_then(|handle| handle.join().ok())
            .unwrap_or_default();
        let write_err = self.writer_error.lock().ok().and_then(|g| g.clone());
        remove_if_exists(self.temp_wav.as_deref());
        let result = complete_video_output(
            check_ffmpeg_exit(status, &stderr, write_err),
            &self.staging_output,
            &self.output,
        );
        self.finished = true;
        result
    }

    /// Abort encoding and kill the `ffmpeg` child process.
    pub fn cancel(mut self) {
        self.abort_now();
    }

    fn abort_now(&mut self) {
        self.tx_full.take();
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
        if let Some(stderr) = self.stderr.take() {
            let _ = stderr.join();
        }
        remove_if_exists(self.temp_wav.as_deref());
        if !self.finished {
            discard_video_output(&self.staging_output);
        }
        self.finished = true;
    }
}

impl Drop for VideoEncoder {
    fn drop(&mut self) {
        if !self.finished {
            self.abort_now();
        }
    }
}

fn run_writer(
    mut stdin: std::process::ChildStdin,
    rx_full: Receiver<Vec<u8>>,
    tx_free: Sender<Vec<u8>>,
    error_slot: Arc<Mutex<Option<String>>>,
) {
    while let Ok(frame) = rx_full.recv() {
        if let Err(error) = stdin.write_all(&frame) {
            if let Ok(mut slot) = error_slot.lock() {
                *slot = Some(format!("Cannot write frame to ffmpeg: {error}"));
            }
            break;
        }
        let _ = tx_free.send(frame);
    }
    let _ = stdin.flush();
}

fn read_stderr(pipe: Option<std::process::ChildStderr>) -> String {
    let Some(mut pipe) = pipe else {
        return String::new();
    };
    let mut text = String::new();
    let _ = pipe.read_to_string(&mut text);
    text.trim().to_owned()
}

fn join_opt<T>(handle: &mut Option<JoinHandle<T>>) {
    if let Some(handle) = handle.take() {
        let _ = handle.join();
    }
}

fn check_ffmpeg_exit(
    status: std::process::ExitStatus,
    stderr: &str,
    write_err: Option<String>,
) -> Result<(), String> {
    if !status.success() {
        return Err(format_ffmpeg_failure(status.code(), stderr, write_err));
    }
    if let Some(error) = write_err {
        return Err(error);
    }
    Ok(())
}

fn check_frame_len(actual: usize, expected: usize) -> Result<(), String> {
    if actual == expected {
        Ok(())
    } else {
        Err("Video frame size mismatch.".into())
    }
}

fn enqueue_frame(
    sender: &SyncSender<Vec<u8>>,
    frame: Vec<u8>,
    writer_error: Option<String>,
) -> Result<(), String> {
    sender.try_send(frame).map_err(|error| match error {
        mpsc::TrySendError::Full(_) => "Video frame queue is full.".into(),
        mpsc::TrySendError::Disconnected(_) => {
            writer_error.unwrap_or_else(|| "ffmpeg closed the frame pipe unexpectedly.".into())
        }
    })
}

fn format_ffmpeg_failure(code: Option<i32>, stderr: &str, write_err: Option<String>) -> String {
    if !stderr.is_empty() {
        return format!("ffmpeg failed: {stderr}");
    }
    if let Some(error) = write_err {
        return error;
    }
    match code {
        Some(code) => format!("ffmpeg exited with status {code}."),
        None => "ffmpeg terminated unexpectedly.".into(),
    }
}

fn remove_if_exists(path: Option<&Path>) {
    if let Some(path) = path {
        let _ = std::fs::remove_file(path);
    }
}

fn publish_video_output(staging: &Path, output: &Path) -> Result<(), String> {
    std::fs::rename(staging, output).map_err(crate::atomic_file::error_text)
}

fn complete_video_output(
    encode_result: Result<(), String>,
    staging: &Path,
    output: &Path,
) -> Result<(), String> {
    let result = encode_result.and_then(|()| publish_video_output(staging, output));
    discard_video_output(staging);
    result
}

fn discard_video_output(staging: &Path) {
    remove_if_exists(Some(staging));
}

fn ffmpeg_command() -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = Command::new("ffmpeg");
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(windows))]
    {
        Command::new("ffmpeg")
    }
}

fn probe_nvenc(width: u32, height: u32) -> bool {
    let size = format!("{width}x{height}");
    let source = format!("color=c=black:s={size}:d=0.05");
    let mut args: Vec<OsString> = [
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "lavfi",
        "-i",
        &source,
        "-frames:v",
        "1",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    push_codec_args(&mut args, true);
    push_str_args(&mut args, &["-f", "null", "-"]);
    ffmpeg_command()
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn spawn_ffmpeg(args: &[OsString]) -> Result<Child, String> {
    ffmpeg_command()
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| {
            format!("Cannot start ffmpeg (install ffmpeg and put it on PATH): {error}")
        })
}

/// Build the `ffmpeg` command arguments for raw RGBA input + WAV audio muxing.
pub fn ffmpeg_args(
    config: &VideoExportConfig,
    audio_path: &Path,
    use_nvenc: bool,
) -> Vec<OsString> {
    let size = format!("{}x{}", config.width, config.height);
    let fps = config.fps.to_string();
    let mut args: Vec<OsString> = [
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "rawvideo",
        "-pixel_format",
        "rgba",
        "-video_size",
        &size,
        "-framerate",
        &fps,
        "-i",
        "pipe:0",
        "-i",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    args.push(audio_path.as_os_str().to_owned());
    push_str_args(
        &mut args,
        &["-map", "0:v:0", "-map", "1:a:0", "-vf", BT709_FILTER],
    );
    push_codec_args(&mut args, use_nvenc);
    push_str_args(
        &mut args,
        &[
            "-color_range",
            "tv",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
            "-c:a",
            "aac",
            "-b:a",
            "384k",
            "-ar",
            "48000",
            "-movflags",
            "+faststart",
        ],
    );
    args.push(config.output.as_os_str().to_owned());
    args
}

fn push_str_args(args: &mut Vec<OsString>, items: &[&str]) {
    args.extend(items.iter().map(OsString::from));
}

fn push_codec_args(args: &mut Vec<OsString>, use_nvenc: bool) {
    if use_nvenc {
        push_str_args(
            args,
            &[
                "-c:v",
                "h264_nvenc",
                "-preset",
                "p7",
                "-tune",
                "hq",
                "-rc",
                "vbr",
                "-cq",
                "16",
                "-b:v",
                "0",
                "-maxrate",
                "60M",
                "-bufsize",
                "60M",
                "-profile:v",
                "high",
                "-bf",
                "2",
            ],
        );
    } else {
        push_str_args(
            args,
            &[
                "-c:v",
                "libx264",
                "-preset",
                "medium",
                "-crf",
                "16",
                "-profile:v",
                "high",
                "-maxrate",
                "60M",
                "-bufsize",
                "60M",
            ],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folder::TestFolder;

    #[test]
    fn config_validation_rejects_odd_sizes_and_bad_fps() {
        let dir = TestFolder::new("mixjam-video-cfg");
        let output = dir.as_path().join("out.mp4");
        let ok = VideoExportConfig {
            output: output.clone(),
            audio: None,
            width: 2560,
            height: 1440,
            fps: 60,
        };
        assert_eq!(ok.validate(), Ok(()));

        let odd = VideoExportConfig {
            width: 2559,
            ..ok.clone()
        };
        assert!(odd.validate().is_err());

        let zero_fps = VideoExportConfig {
            fps: 0,
            ..ok.clone()
        };
        assert!(zero_fps.validate().is_err());

        let missing_audio = VideoExportConfig {
            audio: Some(dir.as_path().join("missing.wav")),
            ..ok
        };
        assert!(missing_audio.validate().is_err());
    }

    #[test]
    fn config_validation_rejects_output_aliasing_external_audio() {
        let dir = TestFolder::new("mixjam-video-alias");
        let audio = dir.as_path().join("source.mp4");
        std::fs::write(&audio, b"fixture").unwrap();
        let cfg = VideoExportConfig {
            output: audio.clone(),
            audio: Some(audio),
            width: 640,
            height: 360,
            fps: 30,
        };
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn config_validation_requires_mp4_output_extension() {
        let dir = TestFolder::new("mixjam-video-extension");
        let cfg = VideoExportConfig {
            output: dir.as_path().join("out.mkv"),
            audio: None,
            width: 640,
            height: 360,
            fps: 30,
        };
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn low_sample_rate_keeps_source_duration_for_frame_count() {
        let pcm = Pcm {
            sample_rate: 4000,
            channels: 1,
            samples: vec![0.0; 400],
        };
        assert_eq!(analyze_pcm_frames(&pcm, 25).len(), 3);
    }

    #[test]
    fn frame_before_first_completed_analysis_block_uses_silence_features() {
        let future = BandFeatures {
            level: 0.75,
            ..BandFeatures::default()
        };
        let timeline = vec![(ANALYZE_CHUNK_FRAMES as u64, future)];
        let frames = sample_timeline(&timeline, 7, 48_000, 60);
        assert_eq!(frames[0].level, 0.0);
        assert_eq!(frames[1].level, 0.0);
        assert_eq!(frames[6].level, 0.75);
    }

    #[test]
    fn project_audio_temp_file_does_not_replace_a_colliding_user_file() {
        let dir = TestFolder::new("mixjam-video-temp");
        let output = dir.as_path().join("mix.mp4");
        let existing = dir.as_path().join(format!(
            ".mix.{}.mixjam-video-audio.wav",
            std::process::id()
        ));
        std::fs::write(&existing, b"keep me").unwrap();
        let pcm = Pcm {
            sample_rate: 48_000,
            channels: 1,
            samples: vec![0.0; 16],
        };

        let temp = write_temp_audio(&output, &pcm).unwrap();
        assert_ne!(temp, existing);
        assert_eq!(std::fs::read(&existing).unwrap(), b"keep me");
        assert!(temp.is_file());
        std::fs::remove_file(temp).unwrap();
    }

    #[test]
    fn completed_staging_file_replaces_output_by_rename() {
        let dir = TestFolder::new("mixjam-video-publish");
        let output = dir.as_path().join("out.mp4");
        let staging = dir.as_path().join(".out.temporary.mp4");
        std::fs::write(&output, b"old complete video").unwrap();
        std::fs::write(&staging, b"new complete video").unwrap();

        publish_video_output(&staging, &output).unwrap();

        assert_eq!(std::fs::read(&output).unwrap(), b"new complete video");
        assert!(!staging.exists());
    }

    #[test]
    fn failed_encode_discards_stage_and_preserves_existing_output() {
        let dir = TestFolder::new("mixjam-video-encode-error");
        let output = dir.as_path().join("out.mp4");
        let staging = dir.as_path().join(".out.temporary.mp4");
        std::fs::write(&output, b"old complete video").unwrap();
        std::fs::write(&staging, b"partial video").unwrap();

        assert!(complete_video_output(Err("ffmpeg failed".into()), &staging, &output).is_err());

        assert_eq!(std::fs::read(&output).unwrap(), b"old complete video");
        assert!(!staging.exists());
    }

    #[test]
    fn cancelling_encoder_discards_stage_and_preserves_existing_output() {
        let dir = TestFolder::new("mixjam-video-discard");
        let output = dir.as_path().join("out.mp4");
        let staging = dir.as_path().join(".out.temporary.mp4");
        std::fs::write(&output, b"old complete video").unwrap();
        std::fs::write(&staging, b"partial video").unwrap();

        let (tx_full, _) = mpsc::sync_channel(1);
        let (_, rx_free) = mpsc::channel();
        let encoder = VideoEncoder {
            frame_bytes: 0,
            tx_full: Some(tx_full),
            rx_free,
            writer_error: Arc::new(Mutex::new(None)),
            writer: None,
            stderr: None,
            child: None,
            temp_wav: None,
            output: output.clone(),
            staging_output: staging.clone(),
            finished: false,
        };
        encoder.cancel();

        assert_eq!(std::fs::read(&output).unwrap(), b"old complete video");
        assert!(!staging.exists());
    }

    #[test]
    fn analyze_pcm_frames_matches_duration_and_tracks_signal_energy() {
        let sr = 48_000_u32;
        let frames = sr as usize; // 1.0 second
        let mut samples = vec![0.0_f32; frames * 2];
        // Second half carries an 80 Hz bass tone.
        for i in (frames / 2)..frames {
            let s = (2.0 * std::f32::consts::PI * 80.0 * i as f32 / sr as f32).sin() * 0.6;
            samples[i * 2] = s;
            samples[i * 2 + 1] = s;
        }
        let pcm = Pcm {
            sample_rate: sr,
            channels: 2,
            samples,
        };
        let out = analyze_pcm_frames(&pcm, 60);
        assert_eq!(out.len(), 60);
        assert!(out[5].level < 0.01);
        assert!(out[50].level > 0.25);
        assert!(out[50].fast[0] > out[50].fast[3]);
    }

    #[test]
    fn offline_song_end_uses_audio_duration_when_low_fps_rounds_up_a_frame() {
        let pcm = Pcm {
            sample_rate: 48_000,
            channels: 1,
            samples: vec![0.0; 4_800], // 0.1 seconds
        };

        // At 1 FPS the analyzer emits one frame, but that does not make the
        // 0.1-second source one second long.
        assert_eq!(analyze_pcm_frames(&pcm, 1).len(), 1);
        assert!((pcm_duration_bars(&pcm, 120.0) - 0.05).abs() < 1e-6);
    }

    #[test]
    fn beat_clock_aligns_bar_boundaries_at_160_bpm() {
        // At 160 BPM, one bar is 1.5 seconds = 90 frames at 60 FPS.
        let sections = vec![
            Section {
                start_tick: 0,
                name: "Intro".into(),
            },
            Section {
                start_tick: TICKS_PER_BAR * 8,
                name: "Drop".into(),
            },
        ];
        let start = beat_at_frame(0, 60, 160.0, &sections);
        assert_eq!(start.bar_index, 0);
        assert_eq!(start.beat_phase, 0.0);
        assert_eq!(start.section_name.as_deref(), Some("Intro"));

        let bar8 = beat_at_frame(90 * 8, 60, 160.0, &sections);
        assert_eq!(bar8.bar_index, 8);
        assert!(bar8.bar_phase < 1e-4);
        assert_eq!(bar8.section_name.as_deref(), Some("Drop"));
    }

    #[test]
    fn ffmpeg_args_sets_bt709_and_codec_flags() {
        let cfg = VideoExportConfig {
            output: PathBuf::from("out.mp4"),
            audio: None,
            width: 2560,
            height: 1440,
            fps: 60,
        };
        let nv = ffmpeg_args(&cfg, Path::new("master.wav"), true);
        let nv_str: Vec<String> = nv
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        assert!(nv_str.contains(&"h264_nvenc".to_string()));
        assert!(nv_str.contains(&"2560x1440".to_string()));
        assert!(nv_str.contains(&"bt709".to_string()));
        assert!(nv_str.contains(&"+faststart".to_string()));
        assert_eq!(nv_str.last().map(String::as_str), Some("out.mp4"));

        let sw = ffmpeg_args(&cfg, Path::new("master.wav"), false);
        let sw_str: Vec<String> = sw
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        assert!(sw_str.contains(&"libx264".to_string()));
    }
}
