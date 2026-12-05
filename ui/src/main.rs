//! The executable: command-line commands and the native window. This file is
//! the composition root, so it may name backend modules beside the
//! application API; the frontend views in this crate may not.

use mixjam_techno::{
    agent, audio,
    engine::Project,
    legacy_mix,
    library::{Library, MAX_LIBRARY_FOLDERS},
    products::{LibraryBinding, Product},
    project_io,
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

fn map_stems_error(error: String) -> RunError {
    if error == audio::NO_TRACK_SOUNDS {
        RunError::NoTrackSounds(error)
    } else {
        RunError::Message(error)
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

fn replace_provider(library: &mut Library, binding: &LibraryBinding) -> Result<(), String> {
    let mut candidate = library.clone();
    if candidate.source_root(binding.product).is_some() {
        candidate.remove_product(binding.product);
    }
    candidate.register(
        binding.product,
        &binding.root,
        &project_io::reference_samples_root(),
    )?;
    *library = candidate;
    Ok(())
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

struct LoadedWorkspace {
    library: Library,
    startup_messages: Vec<String>,
    explicit_providers: Vec<Product>,
    samples: Vec<PathBuf>,
    source_bpm: f64,
    background_scan: bool,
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

fn load_saved_wave_config(
    samples: &mut Vec<PathBuf>,
    source_bpm: &mut Option<f64>,
    startup_messages: &mut Vec<String>,
) {
    if !samples.is_empty() {
        return;
    }
    match project_io::load_wave_config() {
        Ok(Some(config)) => {
            *samples = config.roots;
            // A tempo given on the command line overrides the saved one.
            *source_bpm = source_bpm.or(Some(config.source_bpm));
        }
        Ok(None) => {}
        Err(error) => startup_messages.push(error),
    }
}

fn load_persisted_providers(library: &mut Library, startup_messages: &mut Vec<String>) {
    // Libraries added in the Libraries panel persist in libraries.json. The
    // selected WAV folder already identifies its own products and wins.
    match project_io::load_library_config(&project_io::data_root()) {
        Ok(bindings) => {
            for binding in bindings {
                if library.source_root(binding.product).is_some()
                    && !library.is_sparse_wav_product(binding.product)
                {
                    continue;
                }
                if let Err(error) = replace_provider(library, &binding) {
                    startup_messages.push(error);
                }
            }
        }
        Err(error) => startup_messages.push(error),
    }
}

fn collect_catalog_problems(is_gui: bool) -> Vec<String> {
    let mut startup_messages = Vec::new();
    for (file, error) in mixjam_techno::catalog::catalogs().problems() {
        push_startup_issue(
            is_gui,
            &mut startup_messages,
            format!("The application did not load sample catalog {file}: {error}"),
        );
    }
    startup_messages
}

fn resolve_wave_inputs(
    cli: &CliArgs,
    is_gui: bool,
    startup_messages: &mut Vec<String>,
) -> (Vec<PathBuf>, f64) {
    let mut samples = cli.samples.clone();
    let mut source_bpm = cli.source_bpm;
    if is_gui {
        load_saved_wave_config(&mut samples, &mut source_bpm, startup_messages);
    }
    (samples, source_bpm.unwrap_or(140.0))
}

fn should_scan_in_background(is_gui: bool, samples: &[PathBuf]) -> bool {
    // The window opens at once and scans its sample folder in the background.
    // Interface captures keep the synchronous scan so that they are complete.
    is_gui && !samples.is_empty() && std::env::var_os("MIXJAM_TECHNO_CAPTURE_TO").is_none()
}

fn load_initial_library(
    is_gui: bool,
    samples: &[PathBuf],
    source_bpm: f64,
    background_scan: bool,
    startup_messages: &mut Vec<String>,
) -> Result<Library, RunError> {
    if samples.is_empty() || background_scan {
        return Ok(Library::empty());
    }
    match project_io::open_wav_folders_cached(&project_io::data_root(), samples, source_bpm, None) {
        Ok(loaded) => {
            // The other library folders load without the one that cannot.
            for (root, error) in loaded.unloaded_roots() {
                push_startup_issue(
                    is_gui,
                    startup_messages,
                    format!(
                        "The application did not load library {}: {error}",
                        root.display()
                    ),
                );
            }
            Ok(loaded)
        }
        Err(error) if is_gui => {
            startup_messages.push(error);
            Ok(Library::empty())
        }
        Err(error) => Err(error.into()),
    }
}

fn apply_cli_providers(cli: &CliArgs, library: &mut Library) -> Result<Vec<Product>, RunError> {
    // Providers named on the command line replace the same products in the WAV folder.
    let mut explicit_providers: Vec<Product> = cli
        .additional_libraries
        .iter()
        .map(|binding| binding.product)
        .collect();
    if let Some(root) = &cli.app {
        explicit_providers.push(Product::T2);
        // An explicit provider replaces a T2 binding derived from the WAV folder.
        replace_provider(
            library,
            &LibraryBinding {
                product: Product::T2,
                root: root.clone(),
            },
        )?;
    }
    for binding in &cli.additional_libraries {
        replace_provider(library, binding)?;
    }
    Ok(explicit_providers)
}

fn load_workspace(cli: &CliArgs) -> Result<LoadedWorkspace, RunError> {
    let is_gui = cli.command.is_gui();
    let mut startup_messages = collect_catalog_problems(is_gui);
    let (samples, source_bpm) = resolve_wave_inputs(cli, is_gui, &mut startup_messages);
    let background_scan = should_scan_in_background(is_gui, &samples);
    let mut library = load_initial_library(
        is_gui,
        &samples,
        source_bpm,
        background_scan,
        &mut startup_messages,
    )?;
    if is_gui {
        load_persisted_providers(&mut library, &mut startup_messages);
    }
    let explicit_providers = apply_cli_providers(cli, &mut library)?;
    Ok(LoadedWorkspace {
        library,
        startup_messages,
        explicit_providers,
        samples,
        source_bpm,
        background_scan,
    })
}

fn run_inspect(library: &Library) {
    let catalogs = mixjam_techno::catalog::catalogs();
    let mapped = library
        .samples
        .iter()
        .filter(|s| s.wav_path.is_some())
        .count();
    println!(
        "{}",
        serde_json::json!({"samples":library.samples.len(),"name_and_frame_matched_wavs":mapped,"unresolved_wav_mappings":library.samples.len()-mapped,"archive":library.archive_path,"sample_folders":library.wav_roots(),
            "unloaded_sample_folders":library.unloaded_roots().iter().map(|(folder,error)| serde_json::json!({"folder":folder,"error":error})).collect::<Vec<_>>(),
            "audio_verified_identities":library.verified_count(),
            "folder_tempos":library.folder_tempos().iter().map(|(folder,bpm,count)| serde_json::json!({"folder":folder,"bpm":bpm,"wavs":count})).collect::<Vec<_>>(),
            "wavs_with_different_audio":library.unverified_waves().map(|(id,path)| serde_json::json!({"id":id,"path":path})).collect::<Vec<_>>(),
            "skipped_wavs":library.skipped_waves().iter().map(|(path,error)| serde_json::json!({"path":path,"error":error})).collect::<Vec<_>>(),
            "duplicate_copies":library.duplicate_copies().len(),"duplicate_copy_examples":library.duplicate_copies().iter().take(5).collect::<Vec<_>>(),
            "catalogs":{"folder":catalogs.folder(),"releases":catalogs.releases(),
                "unloaded_files":catalogs.problems().iter().map(|(file,error)| serde_json::json!({"file":file,"error":error})).collect::<Vec<_>>()},
            "tracks":mixjam_techno::engine::TRACK_COUNT,"supported_bpms":mixjam_techno::engine::SUPPORTED_BPMS,
            "libraries":library.bindings().iter().map(|binding| serde_json::json!({"product":binding.product.slug(),
                "samples":library.samples.iter().filter(|sample| Product::sample_key(sample.id).is_some_and(|(product,_)|product==binding.product)).count()})).collect::<Vec<_>>()})
    );
}

fn read_sorted_mix_paths(folder: &std::path::Path) -> Result<Vec<PathBuf>, RunError> {
    let entries = std::fs::read_dir(folder).map_err(|e| RunError::Message(e.to_string()))?;
    let mut paths = Vec::new();
    for entry in entries {
        let path = entry.map_err(|e| RunError::Message(e.to_string()))?.path();
        if is_mix_file(&path) {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

fn is_mix_file(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mix"))
}

fn count_unmapped_clips(project: &Project, library: &Library) -> usize {
    let mut missing = 0;
    for clip in &project.clips {
        if library
            .sample_by_id(clip.sample_id)
            .is_none_or(|sample| sample.wav_path.is_none())
        {
            missing += 1;
        }
    }
    missing
}

fn run_verify_fixtures(cli: &CliArgs, library: &Library) -> Result<(), RunError> {
    let root = cli
        .app
        .as_ref()
        .ok_or("verify-fixtures requires --app PATH to the development fixtures.")?;
    let folder = root.join("\x65Jay").join("mix");
    let paths = read_sorted_mix_paths(&folder)?;
    if paths.is_empty() {
        return Err("Found no demo mixes.".into());
    }
    for path in &paths {
        let p = legacy_mix::load(path, library)?;
        let missing = count_unmapped_clips(&p, library);
        println!(
            "{}: {} clips, {} ticks, {} clip references without name/frame WAV associations (original archive remains available)",
            path.file_name().unwrap().to_string_lossy(),
            p.clips.len(),
            p.end_tick(),
            missing
        );
    }
    println!("Parsed and validated {} original demo mixes.", paths.len());
    Ok(())
}

fn run_convert(cli: &CliArgs, library: &Library) -> Result<(), RunError> {
    let path = cli.mix.as_ref().ok_or("convert requires --mix PATH.")?;
    let target = cli
        .output
        .as_ref()
        .ok_or("convert requires --output FILE.mixjam.")?;
    let (project, resolved_library) = project_io::open(path, library)?;
    project_io::save_with_library(&project, &resolved_library, target)?;
    println!(
        "{}",
        serde_json::json!({"tracks":project.tracks.len(),"bpm":project.bpm,"clips":project.clips.len(),"import_notices":project.import_notices,"source_notices":project.source_notices,"output":target})
    );
    Ok(())
}

/// Where `render` writes: one mix, or each track and FX return.
enum RenderTarget<'a> {
    Mix(&'a PathBuf),
    Stems(&'a PathBuf),
}

fn resolve_render_target(cli: &CliArgs) -> Result<RenderTarget<'_>, RunError> {
    match (&cli.output, &cli.stems) {
        (Some(wav), None) => Ok(RenderTarget::Mix(wav)),
        (None, Some(folder)) => Ok(RenderTarget::Stems(folder)),
        _ => Err("render requires either --output WAV or --stems FOLDER.".into()),
    }
}

fn write_render_target(
    session: &mixjam_techno::application::Session,
    target: RenderTarget<'_>,
) -> Result<(), RunError> {
    match target {
        RenderTarget::Mix(wav) => {
            session.export(wav)?;
            println!(
                "Wrote stereo audio at {} Hz to {}",
                audio::Mix::SAMPLE_RATE,
                wav.display()
            );
        }
        RenderTarget::Stems(folder) => {
            let written = session.export_tracks(folder).map_err(map_stems_error)?;
            println!(
                "Wrote {written} as stereo audio at {} Hz to {}",
                audio::Mix::SAMPLE_RATE,
                folder.display()
            );
        }
    }
    Ok(())
}

fn run_render(cli: &CliArgs, library: &Library) -> Result<(), RunError> {
    let path = cli.mix.as_ref().ok_or("render requires --mix PATH.")?;
    let target = resolve_render_target(cli)?;
    let (p, resolved_library) = project_io::open(path, library)?;
    for notice in &p.import_notices {
        println!(
            "Imported tempo: {} -> {} BPM.",
            notice.source_bpm, notice.target_bpm
        );
    }
    let session = mixjam_techno::application::Session::headless(Arc::new(resolved_library), p)?;
    write_render_target(&session, target)
}

fn parse_window_size() -> [f32; 2] {
    std::env::var("MIXJAM_TECHNO_WINDOW_SIZE")
        .ok()
        .and_then(|value| {
            let (w, h) = value.split_once('x')?;
            let w = w.parse::<f32>().ok()?;
            let h = h.parse::<f32>().ok()?;
            ((960.0..=3840.0).contains(&w) && (720.0..=2160.0).contains(&h)).then_some([w, h])
        })
        .unwrap_or([1440.0, 1000.0])
}

struct GuiStartup {
    workspace: LoadedWorkspace,
    project: Project,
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
    let server = agent::Server::start(port, &project_io::data_root())?;
    println!("Agent control: 127.0.0.1:{}", server.port());
    Ok(Some(server))
}

fn gui_native_options() -> Result<eframe::NativeOptions, RunError> {
    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!("../../assets/app/mixjam-techno.png"))
            .map_err(|error| format!("Cannot load the application icon: {error}"))?;
    Ok(eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_inner_size(parse_window_size())
            .with_min_inner_size([960.0, 720.0]),
        ..Default::default()
    })
}

fn build_gui_app(
    cc: &eframe::CreationContext<'_>,
    startup: GuiStartup,
) -> Result<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>> {
    let LoadedWorkspace {
        library,
        mut startup_messages,
        explicit_providers,
        samples,
        source_bpm,
        background_scan,
    } = startup.workspace;
    let mut session = mixjam_techno::application::Session::new(Arc::new(library), startup.project)?;
    session.prefer_providers(&explicit_providers);
    startup_messages.extend(session.start_up(
        background_scan.then_some((samples.as_slice(), source_bpm)),
        startup.mix.as_deref(),
    ));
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

fn run_gui(cli: &CliArgs, workspace: LoadedWorkspace) -> Result<(), RunError> {
    // The session opens `--mix` itself, so that Save replaces the song
    // and an open error shows in the window.
    let project = Project {
        libraries: workspace.library.bindings().to_vec(),
        imported_samples: workspace.library.imported_samples().into(),
        ..Project::default()
    };
    // The window saves the song in place, so it keeps a full path.
    let mix = resolve_gui_mix_path(cli.mix.as_ref())?;
    // Claim the port before the window opens, so that a port in
    // use is a startup error.
    let agent_server = start_optional_agent(cli.agent_port)?;
    let options = gui_native_options()?;
    let capture_error = Arc::new(std::sync::Mutex::new(None));
    let startup = GuiStartup {
        workspace,
        project,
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

fn dispatch_command(cli: &CliArgs, workspace: LoadedWorkspace) -> Result<(), RunError> {
    match cli.command {
        Command::Inspect => {
            run_inspect(&workspace.library);
            Ok(())
        }
        Command::VerifyFixtures => run_verify_fixtures(cli, &workspace.library),
        Command::Convert => run_convert(cli, &workspace.library),
        Command::Render => run_render(cli, &workspace.library),
        Command::Gui => run_gui(cli, workspace),
        Command::Help => Ok(()),
    }
}

fn run() -> Result<(), RunError> {
    ensure_production_storage(cfg!(debug_assertions), mixjam_techno::TEST_SUPPORT)?;
    let cli = parse_args(std::env::args_os().skip(1))?;
    if let Some(request) = &cli.agent_request {
        return run_agent_subcommand(cli.agent_port, request);
    }
    if cli.command == Command::Help {
        print_help();
        return Ok(());
    }
    let workspace = load_workspace(&cli)?;
    dispatch_command(&cli, workspace)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mixjam_techno::test_folder::TestFolder;

    #[test]
    fn failed_provider_replacement_keeps_scanned_samples() {
        let root = TestFolder::new("mixjam-provider");
        audio::Pcm {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![0.25; 32],
        }
        .write_wav(&root.join("sample.wav"))
        .unwrap();
        let mut library = Library::empty();
        library.import_wav_folder(&root, 140.0).unwrap();
        library
            .register_wav_product(
                Product::T2,
                &root,
                &[mixjam_techno::catalog::WaveMetadata {
                    native_id: 174,
                    code: "sample".into(),
                    label_key: mixjam_techno::catalog::label_key("Sample"),
                    group_name: "Wave".into(),
                    bars: 1,
                    source_bpm: 140.0,
                    frame_count: 32,
                    pcm_digest: None,
                }],
            )
            .unwrap();
        let before = library.bindings().to_vec();
        assert!(
            replace_provider(
                &mut library,
                &LibraryBinding {
                    product: Product::T2,
                    root: root.join("missing")
                }
            )
            .is_err()
        );
        assert_eq!(library.bindings(), before);
        assert!(library.sample_by_id(174).is_some());
    }

    #[test]
    fn silent_stems_export_maps_to_exit_code_three() {
        let root = TestFolder::new("mixjam-silent-stems");
        let dir = root.join("stems");
        let session = mixjam_techno::application::Session::headless(
            Arc::new(Library::empty()),
            Project::default(),
        )
        .unwrap();
        let error = session
            .export_tracks(&dir)
            .map(|_| ())
            .map_err(map_stems_error);
        assert_eq!(
            error,
            Err(RunError::NoTrackSounds(audio::NO_TRACK_SOUNDS.into()))
        );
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
