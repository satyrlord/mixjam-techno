//! Command-line parsing, presentation, exit codes, and native window wiring.
//! All backend operations go through the application API.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use mixjam_techno::application::{
    LibraryBinding, MAX_LIBRARY_FOLDERS, MIX_SAMPLE_RATE, Product, SUPPORTED_BPMS, TEST_SUPPORT,
    TRACK_COUNT, agent,
    workspace::{Inspection, RenderError, RenderTarget, Sources, Startup, Workspace},
};
use std::{path::PathBuf, process::ExitCode, sync::Arc};

const EXIT_NO_TRACK_SOUNDS: u8 = 3;

#[derive(Debug, PartialEq, Eq)]
enum RunError {
    Message(String),
    NoTrackSounds(String),
}

impl From<String> for RunError {
    fn from(message: String) -> Self {
        Self::Message(message)
    }
}

impl From<&str> for RunError {
    fn from(message: &str) -> Self {
        Self::Message(message.to_owned())
    }
}

impl From<RenderError> for RunError {
    fn from(error: RenderError) -> Self {
        match error {
            RenderError::Failed(message) => Self::Message(message),
            RenderError::NoTrackSounds(message) => Self::NoTrackSounds(message),
        }
    }
}

fn exit_for(result: Result<(), RunError>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(RunError::Message(e)) => {
            // A failed agent request has already printed its reply.
            if !e.is_empty() {
                eprintln!("{e}");
            }
            ExitCode::FAILURE
        }
        Err(RunError::NoTrackSounds(e)) => {
            if !e.is_empty() {
                eprintln!("{e}");
            }
            ExitCode::from(EXIT_NO_TRACK_SOUNDS)
        }
    }
}

fn main() -> ExitCode {
    exit_for(run())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Command {
    Gui,
    Inspect,
    VerifyFixtures,
    Render,
    Convert,
    Help,
}

impl Command {
    fn is_gui(self) -> bool {
        self == Self::Gui
    }
}

struct CliArgs {
    command: Command,
    app: Option<PathBuf>,
    samples: Vec<PathBuf>,
    source_bpm: Option<f64>,
    mix: Option<PathBuf>,
    output: Option<PathBuf>,
    stems: Option<PathBuf>,
    additional_libraries: Vec<LibraryBinding>,
    agent_port: Option<u16>,
    agent_request: Option<Vec<String>>,
}

fn os_text(value: std::ffi::OsString) -> Result<String, RunError> {
    value
        .into_string()
        .map_err(|value| format!("{} is not valid Unicode.", value.to_string_lossy()).into())
}

fn ensure_production_storage(debug_assertions: bool, test_support: bool) -> Result<(), RunError> {
    if !debug_assertions && test_support {
        return Err("This release build includes test-support fixtures; \
             rebuild with cargo build --release --locked."
            .into());
    }
    Ok(())
}

fn collect_os_texts(
    args: impl Iterator<Item = std::ffi::OsString>,
) -> Result<Vec<String>, RunError> {
    let mut items = Vec::new();
    for arg in args {
        items.push(os_text(arg)?);
    }
    Ok(items)
}

fn parse_port_arg(args: &mut impl Iterator<Item = std::ffi::OsString>) -> Result<u16, RunError> {
    let Some(raw) = args.next() else {
        return Err("--agent-port needs a port number.".into());
    };
    let text = raw.to_str().ok_or("--agent-port needs a port number.")?;
    text.parse()
        .map_err(|_| "--agent-port needs a port number.".into())
}

fn parse_library_binding(
    args: &mut impl Iterator<Item = std::ffi::OsString>,
) -> Result<LibraryBinding, RunError> {
    let value = os_text(args.next().ok_or("--library needs PRODUCT=PATH.")?)?;
    let (product, root) = value
        .split_once('=')
        .ok_or("--library needs PRODUCT=PATH.")?;
    Ok(LibraryBinding {
        product: Product::parse(product)?,
        root: PathBuf::from(root),
    })
}

fn push_samples_folder(
    samples: &mut Vec<PathBuf>,
    args: &mut impl Iterator<Item = std::ffi::OsString>,
) -> Result<(), RunError> {
    let folder = PathBuf::from(args.next().ok_or("--samples needs a WAV folder path.")?);
    samples.push(folder);
    if samples.len() > MAX_LIBRARY_FOLDERS {
        return Err(format!("Pass --samples at most {MAX_LIBRARY_FOLDERS} times.").into());
    }
    Ok(())
}

fn parse_source_bpm_arg(
    args: &mut impl Iterator<Item = std::ffi::OsString>,
) -> Result<f64, RunError> {
    let text = os_text(args.next().ok_or("--source-bpm needs a tempo.")?)?;
    text.parse()
        .map_err(|_| "The source tempo must be a number.".into())
}

fn validate_source_bpm(source_bpm: Option<f64>) -> Result<(), RunError> {
    if source_bpm.is_some_and(|bpm| !bpm.is_finite() || bpm <= 0.0) {
        return Err("The source tempo must be finite and positive.".into());
    }
    Ok(())
}

fn parse_command_token(token: &str) -> Option<Command> {
    match token {
        "inspect" => Some(Command::Inspect),
        "verify-fixtures" => Some(Command::VerifyFixtures),
        "render" => Some(Command::Render),
        "convert" => Some(Command::Convert),
        "gui" => Some(Command::Gui),
        _ => None,
    }
}

fn parse_session_flag(
    cli: &mut CliArgs,
    token: &str,
    args: &mut impl Iterator<Item = std::ffi::OsString>,
) -> Result<bool, RunError> {
    match token {
        "--agent" => cli.agent_port = cli.agent_port.or(Some(agent::DEFAULT_PORT)),
        "--agent-port" => cli.agent_port = Some(parse_port_arg(args)?),
        "--source-bpm" => cli.source_bpm = Some(parse_source_bpm_arg(args)?),
        _ => return Ok(false),
    }
    Ok(true)
}

fn parse_app_arg(args: &mut impl Iterator<Item = std::ffi::OsString>) -> Result<PathBuf, RunError> {
    Ok(PathBuf::from(
        args.next().ok_or("--app needs a provider path.")?,
    ))
}

fn parse_library_flag(
    cli: &mut CliArgs,
    token: &str,
    args: &mut impl Iterator<Item = std::ffi::OsString>,
) -> Result<bool, RunError> {
    match token {
        "--app" => cli.app = Some(parse_app_arg(args)?),
        "--library" => cli.additional_libraries.push(parse_library_binding(args)?),
        "--samples" => push_samples_folder(&mut cli.samples, args)?,
        _ => return Ok(false),
    }
    Ok(true)
}

fn parse_path_arg(
    args: &mut impl Iterator<Item = std::ffi::OsString>,
    missing: &'static str,
) -> Result<PathBuf, RunError> {
    Ok(PathBuf::from(args.next().ok_or(missing)?))
}

fn parse_io_flag(
    cli: &mut CliArgs,
    token: &str,
    args: &mut impl Iterator<Item = std::ffi::OsString>,
) -> Result<bool, RunError> {
    match token {
        "--mix" => cli.mix = Some(parse_path_arg(args, "--mix needs a project path.")?),
        "--output" => cli.output = Some(parse_path_arg(args, "--output needs an output path.")?),
        "--stems" => cli.stems = Some(parse_path_arg(args, "--stems needs a folder path.")?),
        _ => return Ok(false),
    }
    Ok(true)
}

fn parse_cli_token(
    cli: &mut CliArgs,
    token: &str,
    args: &mut impl Iterator<Item = std::ffi::OsString>,
) -> Result<(), RunError> {
    if let Some(command) = parse_command_token(token) {
        cli.command = command;
        return Ok(());
    }
    if parse_session_flag(cli, token, args)?
        || parse_library_flag(cli, token, args)?
        || parse_io_flag(cli, token, args)?
    {
        return Ok(());
    }
    Err(format!("Unknown argument: {token}. Use --help for usage.").into())
}

fn apply_help_flag(cli: &mut CliArgs, token: &str) -> bool {
    if matches!(token, "--help" | "-h") {
        cli.command = Command::Help;
        return true;
    }
    false
}

fn parse_args(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<CliArgs, RunError> {
    let mut cli = CliArgs {
        command: Command::Gui,
        app: None,
        samples: Vec::new(),
        source_bpm: None,
        mix: None,
        output: None,
        stems: None,
        additional_libraries: Vec::new(),
        agent_port: None,
        agent_request: None,
    };
    while let Some(arg) = args.next() {
        let token = os_text(arg)?;
        // The rest of the line is a request for a running application.
        if token == "agent" {
            cli.agent_request = Some(collect_os_texts(args)?);
            return Ok(cli);
        }
        if apply_help_flag(&mut cli, &token) {
            return Ok(cli);
        }
        parse_cli_token(&mut cli, &token, &mut args)?;
    }
    validate_source_bpm(cli.source_bpm)?;
    Ok(cli)
}

fn push_startup_issue(is_gui: bool, startup_messages: &mut Vec<String>, message: String) {
    if is_gui {
        startup_messages.push(message);
    } else {
        eprintln!("{message}");
    }
}

fn load_workspace(cli: &CliArgs, messages: &mut Vec<String>) -> Result<Workspace, RunError> {
    let is_gui = cli.command.is_gui();
    let startup = if !is_gui {
        Startup::Headless
    } else if std::env::var_os("MIXJAM_TECHNO_CAPTURE_TO").is_some()
        && std::env::var("MIXJAM_TECHNO_CAPTURE_VIEW").as_deref() != Ok("player")
    {
        Startup::Window { defer_scan: false }
    } else {
        Startup::Player
    };
    let sources = Sources {
        samples: &cli.samples,
        source_bpm: cli.source_bpm,
        development_root: cli.app.as_deref(),
        providers: &cli.additional_libraries,
    };
    Workspace::load(sources, startup, |message| {
        push_startup_issue(is_gui, messages, message);
    })
    .map_err(RunError::from)
}

fn print_inspection(report: Inspection<'_>) {
    let result = serde_json::json!({
        "samples": report.samples,
        "name_and_frame_matched_wavs": report.mapped,
        "unresolved_wav_mappings": report.samples - report.mapped,
        "archive": report.archive,
        "sample_folders": report.folders,
        "unloaded_sample_folders": report.unloaded.iter()
            .map(|(folder, error)| serde_json::json!({"folder": folder, "error": error}))
            .collect::<Vec<_>>(),
        "audio_verified_identities": report.verified,
        "folder_tempos": report.tempos.iter()
            .map(|(folder, bpm, count)| serde_json::json!({"folder": folder, "bpm": bpm, "wavs": count}))
            .collect::<Vec<_>>(),
        "wavs_with_different_audio": report.unverified.iter()
            .map(|(id, path)| serde_json::json!({"id": id, "path": path}))
            .collect::<Vec<_>>(),
        "skipped_wavs": report.skipped.iter()
            .map(|(path, error)| serde_json::json!({"path": path, "error": error}))
            .collect::<Vec<_>>(),
        "duplicate_copies": report.duplicates.len(),
        "duplicate_copy_examples": report.duplicates.iter().take(5).collect::<Vec<_>>(),
        "catalogs": {
            "folder": report.catalog_folder,
            "releases": report.releases,
            "unloaded_files": report.catalog_problems.iter()
                .map(|(file, error)| serde_json::json!({"file": file, "error": error}))
                .collect::<Vec<_>>(),
        },
        "tracks": TRACK_COUNT,
        "supported_bpms": SUPPORTED_BPMS,
        "libraries": report.providers.iter()
            .map(|(product, count)| serde_json::json!({"product": product.slug(), "samples": count}))
            .collect::<Vec<_>>(),
    });
    println!("{result}");
}

fn run_verify_fixtures(cli: &CliArgs, workspace: &Workspace) -> Result<(), RunError> {
    let root = cli
        .app
        .as_deref()
        .ok_or("verify-fixtures requires --app PATH to the development fixtures.")?;
    let count = workspace.verify_fixtures(root, |fixture| {
        println!(
            "{}: {} clips, {} ticks, {} clip references without name/frame WAV associations \
             (original archive remains available)",
            fixture.name.to_string_lossy(),
            fixture.clips,
            fixture.ticks,
            fixture.unmapped
        );
    })?;
    println!("Parsed and validated {count} original demo mixes.");
    Ok(())
}

fn run_convert(cli: &CliArgs, workspace: &Workspace) -> Result<(), RunError> {
    let path = cli.mix.as_deref().ok_or("convert requires --mix PATH.")?;
    let target = cli
        .output
        .as_deref()
        .ok_or("convert requires --output FILE.mixjam.")?;
    let report = workspace.convert(path, target)?;
    let result = serde_json::json!({
        "tracks": report.tracks,
        "bpm": report.bpm,
        "clips": report.clips,
        "import_notices": report.import_notices,
        "source_notices": report.source_notices,
        "output": target,
    });
    println!("{result}");
    Ok(())
}

fn resolve_render_target(cli: &CliArgs) -> Result<RenderTarget<'_>, RunError> {
    match (&cli.output, &cli.stems) {
        (Some(wav), None) => Ok(RenderTarget::Mix(wav)),
        (None, Some(folder)) => Ok(RenderTarget::Stems(folder)),
        _ => Err("render requires either --output WAV or --stems FOLDER.".into()),
    }
}

fn run_render(cli: &CliArgs, workspace: &Workspace) -> Result<(), RunError> {
    let path = cli.mix.as_deref().ok_or("render requires --mix PATH.")?;
    let target = resolve_render_target(cli)?;
    let written = workspace.render(path, target, |notice| {
        println!(
            "Imported tempo: {} -> {} BPM.",
            notice.source_bpm, notice.target_bpm
        );
    })?;
    let path = written.path.display();
    match written.stems {
        None => println!("Wrote stereo audio at {MIX_SAMPLE_RATE} Hz to {path}"),
        Some(stems) => println!("Wrote {stems} as stereo audio at {MIX_SAMPLE_RATE} Hz to {path}"),
    }
    Ok(())
}

fn parse_window_size(player: bool) -> [f32; 2] {
    std::env::var("MIXJAM_TECHNO_WINDOW_SIZE")
        .ok()
        .and_then(|value| {
            let (w, h) = value.split_once('x')?;
            let w = w.parse::<f32>().ok()?;
            let h = h.parse::<f32>().ok()?;
            ((960.0..=3840.0).contains(&w) && (720.0..=2160.0).contains(&h)).then_some([w, h])
        })
        .unwrap_or(if player {
            mixjam_ui::PLAYER_SIZE
        } else {
            [1440.0, 1000.0]
        })
}

struct GuiStartup {
    workspace: Workspace,
    messages: Vec<String>,
    mix: Option<PathBuf>,
    agent_server: Option<agent::Server>,
    capture_error: Arc<std::sync::Mutex<Option<String>>>,
}

fn resolve_gui_mix_path(mix: Option<&PathBuf>) -> Result<Option<PathBuf>, RunError> {
    let Some(path) = mix else {
        return Ok(None);
    };
    let full =
        std::path::absolute(path).map_err(|error| format!("Cannot use the --mix path: {error}"))?;
    Ok(Some(full))
}

fn start_optional_agent(port: Option<u16>) -> Result<Option<agent::Server>, RunError> {
    let Some(port) = port else {
        return Ok(None);
    };
    let server = agent::Server::start_local(port)?;
    println!("Agent control: 127.0.0.1:{}", server.port());
    Ok(Some(server))
}

fn gui_native_options(player: bool) -> Result<eframe::NativeOptions, RunError> {
    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!("../../assets/app/mixjam-techno.png"))
            .map_err(|error| format!("Cannot load the application icon: {error}"))?;
    Ok(eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_inner_size(parse_window_size(player))
            .with_min_inner_size(if player {
                mixjam_ui::PLAYER_SIZE
            } else {
                [960.0, 720.0]
            }),
        ..Default::default()
    })
}

fn build_gui_app(
    cc: &eframe::CreationContext<'_>,
    startup: GuiStartup,
) -> Result<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>> {
    let source_bpm = startup.workspace.source_bpm();
    let mut startup_messages = startup.messages;
    let session = startup
        .workspace
        .start_session(startup.mix.as_deref(), &mut startup_messages)?;
    let mut app = mixjam_ui::MixJamApp::new(cc, session)?;
    app.set_capture_error_slot(startup.capture_error);
    if let Some(server) = startup.agent_server {
        app.attach_agent(server, &cc.egui_ctx);
    }
    app.set_fallback_bpm(source_bpm);
    app.set_startup_messages(&startup_messages);
    Ok(Box::new(app))
}

fn take_capture_error(slot: &std::sync::Mutex<Option<String>>) -> Result<(), RunError> {
    let taken = match slot.lock() {
        Ok(mut guard) => guard.take(),
        Err(poisoned) => poisoned.into_inner().take(),
    };
    if let Some(error) = taken {
        return Err(RunError::Message(error));
    }
    Ok(())
}

fn run_gui(cli: &CliArgs, workspace: Workspace, messages: Vec<String>) -> Result<(), RunError> {
    // The window saves the song in place, so it keeps a full path.
    let mix = resolve_gui_mix_path(cli.mix.as_ref())?;
    // Claim the port before the window opens, so that a port in
    // use is a startup error.
    let agent_server = start_optional_agent(cli.agent_port)?;
    let options = gui_native_options(workspace.is_player())?;
    let capture_error = Arc::new(std::sync::Mutex::new(None));
    let startup = GuiStartup {
        workspace,
        messages,
        mix,
        agent_server,
        capture_error: Arc::clone(&capture_error),
    };
    eframe::run_native(
        "MIXJAM TECHNO",
        options,
        Box::new(move |cc| build_gui_app(cc, startup)),
    )
    .map_err(|e| RunError::Message(e.to_string()))?;
    take_capture_error(&capture_error)
}

fn run_agent_subcommand(port: Option<u16>, request: &[String]) -> Result<(), RunError> {
    let default_port = port.unwrap_or(agent::DEFAULT_PORT);
    match agent::run_client_on(default_port, request)? {
        true => Ok(()),
        false => Err(RunError::Message(String::new())),
    }
}

fn print_help() {
    println!(
        "MixJam Techno\n\nUsage: mixjam-techno [gui|inspect|verify-fixtures|render|convert] [--app PATH] [--library PRODUCT=PATH] [--samples PATH ...] [--source-bpm BPM] [--mix PATH] [--output PATH] [--stems FOLDER] [--agent] [--agent-port PORT]\n       mixjam-techno agent [--port PORT] COMMAND [name=value ...]\n\nProducts: d1, d2, d3, d4, h1, t1, t2, t3.\nThe editor supports up to 64 tracks and 120, 125, 130, 135, 140, 160, or 180 BPM.\nSelect a WAV folder with --samples PATH, or pass up to 9 library folders with one --samples each. The application merges them into one sound browser. The Sample libraries window does the same. The application requires no original installation. --source-bpm sets the fallback tempo (default 140) for unrecognized WAVs whose loop lengths disagree.\nrender requires --mix and either --output or --stems. convert requires --mix and --output and saves a .mixjam song. render --stems FOLDER writes each track and FX return as its own WAV in FOLDER without the master pedalboard. It exits with code 3 when no track sounds.\nverify-fixtures reads T2 demos.\ngui --agent lets a local agent operate the window on port 47800. --agent-port selects another port. `agent help` lists the requests."
    );
}

fn dispatch_command(cli: &CliArgs) -> Result<(), RunError> {
    let mut messages = Vec::new();
    let workspace = load_workspace(cli, &mut messages)?;
    match cli.command {
        Command::Inspect => {
            print_inspection(workspace.inspect());
            Ok(())
        }
        Command::VerifyFixtures => run_verify_fixtures(cli, &workspace),
        Command::Convert => run_convert(cli, &workspace),
        Command::Render => run_render(cli, &workspace),
        Command::Gui => run_gui(cli, workspace, messages),
        Command::Help => Ok(()),
    }
}

#[cfg(windows)]
fn attach_parent_console() {
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: `AttachConsole(ATTACH_PARENT_PROCESS)` attaches the parent terminal when present,
    // is a no-op if no parent console exists, and preserves already-redirected stdio pipes.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

#[cfg(not(windows))]
fn attach_parent_console() {}

fn run() -> Result<(), RunError> {
    ensure_production_storage(cfg!(debug_assertions), TEST_SUPPORT)?;
    let cli = match parse_args(std::env::args_os().skip(1)) {
        Ok(cli) => cli,
        Err(error) => {
            attach_parent_console();
            return Err(error);
        }
    };
    if !cli.command.is_gui() || cli.agent_request.is_some() || cli.agent_port.is_some() {
        attach_parent_console();
    }
    if let Some(request) = &cli.agent_request {
        return run_agent_subcommand(cli.agent_port, request);
    }
    if cli.command == Command::Help {
        print_help();
        return Ok(());
    }
    dispatch_command(&cli)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_stems_export_maps_to_exit_code_three() {
        let error = Err(RenderError::NoTrackSounds("No track sounds".into()).into());
        assert_eq!(exit_for(error), ExitCode::from(EXIT_NO_TRACK_SOUNDS));
        assert_eq!(
            exit_for(Err(RunError::Message("other error".into()))),
            ExitCode::FAILURE
        );
        assert_eq!(exit_for(Ok(())), ExitCode::SUCCESS);
    }

    #[test]
    fn parse_args_covers_commands_agent_passthrough_and_validation() {
        let os = |items: &[&str]| {
            items
                .iter()
                .map(std::ffi::OsString::from)
                .collect::<Vec<_>>()
                .into_iter()
        };

        let default_cli = parse_args(os(&[])).unwrap();
        assert!(default_cli.command == Command::Gui);
        assert!(default_cli.agent_request.is_none());

        let agent_cli = parse_args(os(&["agent", "song", "--unknown"])).unwrap();
        assert_eq!(
            agent_cli.agent_request,
            Some(vec!["song".into(), "--unknown".into()])
        );

        let too_many = (0..=MAX_LIBRARY_FOLDERS)
            .flat_map(|i| ["--samples".to_string(), format!("folder-{i}")])
            .map(std::ffi::OsString::from);
        assert!(parse_args(too_many).is_err());

        assert!(parse_args(os(&["--source-bpm", "nan"])).is_err());
        assert!(parse_args(os(&["--source-bpm", "0"])).is_err());
        assert!(parse_args(os(&["--bogus"])).is_err());

        let pre_port = parse_args(os(&["--agent-port", "47911", "agent", "--help"])).unwrap();
        assert_eq!(pre_port.agent_port, Some(47911));
        assert_eq!(pre_port.agent_request, Some(vec!["--help".into()]));
        assert!(run_agent_subcommand(pre_port.agent_port, &["--help".into()]).is_ok());
    }

    #[test]
    fn production_storage_guard_rejects_test_support_in_release_builds() {
        assert!(ensure_production_storage(false, false).is_ok());
        assert!(ensure_production_storage(true, false).is_ok());
        assert!(ensure_production_storage(true, true).is_ok());
        assert!(ensure_production_storage(false, true).is_err());
    }
}
