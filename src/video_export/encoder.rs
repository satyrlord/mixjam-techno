//! `ffmpeg` child process, NVENC probe, and bounded frame-writer thread.

use super::VideoExportConfig;
use std::{
    ffi::OsString,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, SyncSender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const PIPE_QUEUE_DEPTH: usize = 4;
const NVENC_PROBE_TIMEOUT: Duration = Duration::from_secs(3);
const BT709_FILTER: &str = "scale=in_range=full:out_color_matrix=bt709:out_range=tv,\
format=yuv420p,\
setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv";

/// Streaming video encoder backed by an `ffmpeg` subprocess.
pub struct VideoEncoder {
    pub(super) frame_bytes: usize,
    pub(super) tx_full: Option<SyncSender<Vec<u8>>>,
    pub(super) rx_free: Receiver<Vec<u8>>,
    pub(super) writer_error: Arc<Mutex<Option<String>>>,
    pub(super) writer: Option<JoinHandle<()>>,
    pub(super) stderr: Option<JoinHandle<String>>,
    pub(super) child: Option<Child>,
    pub(super) temp_wav: Option<PathBuf>,
    pub(super) output: PathBuf,
    pub(super) staging_output: PathBuf,
    pub(super) replace_existing: bool,
    pub(super) finished: bool,
}

impl VideoEncoder {
    pub(super) fn start(
        config: &VideoExportConfig,
        audio_path: &Path,
        temp_wav: Option<PathBuf>,
        replace_existing: bool,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let use_nvenc = probe_nvenc(config.width, config.height, cancel);
        if cancel.load(Ordering::Acquire) {
            return Err("Video export cancelled.".into());
        }
        let (staging_output, reservation) =
            crate::atomic_file::sibling(&config.output, "mixjam-video.mp4")?;
        drop(reservation);
        let (tx_full, rx_full, tx_free, rx_free) = frame_permit_channels(config.frame_bytes());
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
            replace_existing,
            finished: false,
        };
        let stdin = encoder.attach_ffmpeg(config, audio_path, use_nvenc)?;
        encoder.start_stderr_reader()?;
        encoder.start_writer(stdin, rx_full, tx_free)?;
        Ok(encoder)
    }

    fn attach_ffmpeg(
        &mut self,
        config: &VideoExportConfig,
        audio_path: &Path,
        use_nvenc: bool,
    ) -> Result<std::process::ChildStdin, String> {
        let mut staged_config = config.clone();
        staged_config.output = self.staging_output.clone();
        let args = ffmpeg_args(&staged_config, audio_path, use_nvenc);
        let mut child = spawn_ffmpeg(&args)?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Cannot open ffmpeg stdin pipe.".to_string());
        self.child = Some(child);
        stdin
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
            self.replace_existing,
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

type FramePermitChannels = (
    SyncSender<Vec<u8>>,
    Receiver<Vec<u8>>,
    Sender<Vec<u8>>,
    Receiver<Vec<u8>>,
);

fn frame_permit_channels(frame_bytes: usize) -> FramePermitChannels {
    let (tx_full, rx_full) = mpsc::sync_channel::<Vec<u8>>(PIPE_QUEUE_DEPTH);
    let (tx_free, rx_free) = mpsc::channel::<Vec<u8>>();
    for _ in 0..PIPE_QUEUE_DEPTH {
        // These buffers are permits: a frame can only be queued after it
        // takes one, so the bounded send below never waits for capacity.
        tx_free.send(vec![0_u8; frame_bytes]).ok();
    }
    (tx_full, rx_full, tx_free, rx_free)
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

pub(super) fn remove_if_exists(path: Option<&Path>) {
    if let Some(path) = path {
        let _ = std::fs::remove_file(path);
    }
}

pub(super) fn complete_video_output(
    encode_result: Result<(), String>,
    staging: &Path,
    output: &Path,
    replace_existing: bool,
) -> Result<(), String> {
    let result = encode_result.and_then(|()| {
        if replace_existing {
            std::fs::rename(staging, output).map_err(crate::atomic_file::error_text)
        } else {
            crate::atomic_file::publish_new(staging, output)
        }
    });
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

fn probe_nvenc(width: u32, height: u32, cancel: &AtomicBool) -> bool {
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
    let Ok(mut child) = ffmpeg_command()
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let deadline = Instant::now() + NVENC_PROBE_TIMEOUT;
    loop {
        if cancel.load(Ordering::Acquire) {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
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
