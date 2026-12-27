//! Guard for the layout migration: every accessible name that the main window,
//! its lower-panel modules, its tool windows and its modals expose today must
//! still exist after a change, or be listed in `RENAMED` with the name that
//! replaces it. `ui-names.txt` holds the names at the start of the migration.
//!
//! Only after the owner approves a removal, regenerate the list in PowerShell.
//! Set `$env:MIXJAM_TECHNO_WRITE_UI_NAMES = '1'` for this command only.
//! Run this command:
//! `.\tools\runtime\cargo.ps1 -CargoArguments @('test','-p','mixjam-ui','--locked','name_parity')`
//! Even if the test fails, run `Remove-Item Env:MIXJAM_TECHNO_WRITE_UI_NAMES`.
//! Remove expired entries from `RENAMED`.
//! Run the test again.

use super::*;
use mixjam_techno::application::album_review::{
    Shelf,
    covers::{CACHE_LIMIT_BYTES, CoverCache},
};
use mixjam_techno::library::Library;

const BASELINE: &str = include_str!("ui-names.txt");
const BASELINE_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/ui-names.txt");

/// Album Review buttons named after the bundled reviews: data, not controls.
const ALBUM_DATA: &[&str] = &["Open review: ", "Artist filter: ", "Genre filter: "];

/// Approved renames: an old `role<TAB>name` line and the line that replaces it.
const RENAMED: &[(&str, &str)] = &[
    // The full-loop action has a separate name from the expression generator.
    ("button\tRandomise", "button\tNew line"),
    (
        "label\tScale and its root, A to G# with A as the source pitch, shade the rows outside the scale but never block a pitch. Randomise writes a new line in the scale over the pattern's length.",
        "label\tThe scale root is relative. A means the source pitch. In Synth, the left column of the grid shows the sounding pitch.",
    ),
    (
        "label\tLoad and Save, under Pattern, keep the editable draft in JSON with its source file. Load switches to that source, or to the palette sound when the file is missing, and keeps the viewed bar.",
        "label\tSave pattern writes the draft and source path to JSON. Load keeps the viewed bar and uses the palette sound if the source is missing.",
    ),
    // The output limiter stays active during board bypass.
    (
        "label\tEach pedal has an on/off switch at its foot and a lamp beside its name. A \
         pedal that is off keeps its settings and passes the signal on.",
        "label\tThe Limiter stays on. Use the switches on the other pedals to turn them on \
         or off.",
    ),
    (
        "label\tWith every pedal off and Trim at 0 dB, the mix plays exactly as the tracks \
         sum.",
        "label\tLimiter Gain also controls the level in Player. Set Gain to Mute for \
         silence.",
    ),
    (
        "label\tBypass all, beside Preset, skips the whole board, Trim included, for \
         playback and export, so you can master the mix elsewhere. The pedals keep their \
         settings, and the board dims.",
        "label\tBypass all skips Trim and the other pedals. The Limiter stays active during \
         playback and export.",
    ),
    (
        "label\tSongs open with every pedal off unless their file switched one on. A legacy \
         .mix song applies its saved Booster settings; a MixJam v7 project applies its \
         master bus.",
        "label\tIf a song had its Limiter off, it opens with 0 dB Gain and the Limiter key \
         set to Own.",
    ),
    (
        "label\tEvery pedal is off and the trim is at 0 dB: the mix plays unprocessed.",
        "label\tOnly the Limiter is active.",
    ),
    ("label\tNo pedals on", "label\tLimiter only"),
    // The horizontal Sounds panel's sort menu stands without its caption.
    ("label\tSort", "combo_box\tSort order"),
    // Effect Studio / Step Synth Upgrade Phase 1: 6-bay rack, non-destructive switches,
    // and tails.
    (
        "label\tFilter, Echo, and Robotize each have an on/off switch beside their name. \
         Turning a section off discards its settings; turning it on restores its defaults.",
        "label\tFilter, Modulation, Echo, Robotize, and Reverb each have a bypass switch beside \
         their name. Turning a section off bypasses it without losing its settings.",
    ),
    (
        "label\tDirty distortion, Noise distortion, and Output volume are always available. \
         Reset restores all defaults.",
        "label\tDistortion / output and presets adjust Warm, Acid, Fuzz, or Crush saturation, \
         noise, and output volume. Reset restores all defaults.",
    ),
    (
        "label\tCutoff and Color use logarithmic ranges. Echo delay is measured in beats at the \
         source tempo. Echo tails stop at the sample boundary.",
        "label\tCutoff, Modulation rate, and Color use logarithmic ranges. Echo delay is in \
         beats; Tail mode picks Trim, Wrap loop, or Ring out.",
    ),
    // Sample Editor, Time Stretcher, and Effect Studio distilled idle status lines.
    (
        "label\t75600 source frames selected · 1.714 s after pitch",
        "label\tOutput 1.714 s",
    ),
    (
        "label\tSame tempo. Duration is unchanged.",
        "label\tNo tempo change.",
    ),
    (
        "label\tListen before saving. Save sound adds a new WAV to Effect.",
        "label\tListen before saving.",
    ),
    // Time Stretcher: Original BPM is a detected value with a field, not a knob.
    ("slider\tOriginal BPM knob", "number\tOriginal BPM"),
    (
        "label\tClick it to type. Drag the knob, turn the wheel, or press an arrow; Shift drags \
         finely.",
        "label\tThe detected tempo. Change it only if the detection is wrong: click it to type, \
         drag it, or use + and −; with Shift, 10 BPM.",
    ),
    (
        "label\tDouble-click Original for the source tempo, or Target for 140 BPM.",
        "label\tUse detected restores Original BPM. Double-click Target for 140 BPM.",
    ),
    (
        "label\tA lower target makes the sound longer; a higher target makes it shorter.",
        "label\tA lower target makes the sound longer; a higher target makes it shorter. The \
         readout under Target BPM shows the speed and the change in length.",
    ),
    // Sample editor: a waveform trim editor, with the range in seconds.
    ("number\tStart frame", "number\tStart time"),
    ("number\tEnd frame", "number\tEnd time"),
    (
        "button\tIncrease Start frame",
        "button\tIncrease Start time",
    ),
    (
        "button\tDecrease Start frame",
        "button\tDecrease Start time",
    ),
    ("button\tIncrease End frame", "button\tIncrease End time"),
    ("button\tDecrease End frame", "button\tDecrease End time"),
    ("label\tFrame step", "label\tTime step"),
    (
        "label\t+ and − change one frame; with Shift, 100",
        "label\t+ and − change 1 ms; with Shift, 10 ms",
    ),
    (
        "label\tSelect a palette sound or a clip, then open Sample editor. Listen edit previews \
         the result. Save edited sound writes a new WAV, adds it to Wave, and leaves the source \
         unchanged.",
        "label\tPick a sound in the list at the top, or select a palette sound or a clip. Listen \
         previews the edit. Save edited sound writes a new WAV, adds it to Wave, and leaves the \
         source unchanged.",
    ),
    (
        "label\tStart frame is the first frame that is kept, counted from zero. End frame is the \
         first frame that is left out; set it to the frame count to keep the last frame. A frame \
         is one sample of audio.",
        "label\tStart time and End time set the range in seconds. The frame under each is exact: \
         Start is the first frame that is kept, and End is the first frame that is left out.",
    ),
    (
        "label\tThe status line shows the selected frames and the length after pitch, or why \
         editing is unavailable. A missing sound plays silence; resolve it in Import details.",
        "label\tThe status line shows the length after pitch, or why editing is unavailable. A \
         missing sound plays silence; resolve it in Import details.",
    ),
    // Options describes the current Studio surfaces.
    (
        "label\tStudio is plain and flat, Aero is colorful plastic, and Vintage is worn painted \
         metal. Only the look changes. Apply switches it, even while a song plays.",
        "label\tStudio pairs a flat workspace with graphite hardware. Aero uses colorful plastic, \
         and Vintage uses brushed metal. Apply switches the theme, even during playback.",
    ),
    // Sample libraries and Download Manager folded into Options (owner decision 2026-12-21).
    ("button\tFiles", "button\tLibraries"),
    ("button\tOpen sample libraries", "button\tLibraries"),
    ("other\tSAMPLE LIBRARIES", "other\tOPTIONS"),
    ("button\tClose Sample libraries", "button\tClose Options"),
    (
        "button\tCollapse Sample libraries",
        "button\tCollapse Options",
    ),
    (
        "label\tLibrary folders fill the Sounds panel. Changes there take effect right away.",
        "label\tChanges on this page take effect right away.",
    ),
    (
        "label\tChanges take effect right away.",
        "label\tChanges on this page take effect right away.",
    ),
    (
        "label\tAdd a folder of WAV files to fill the Sounds panel.",
        "label\tGet WAV sample packs from official stores or public collections, extract them to \
         a folder, then add that folder below.",
    ),
    (
        "label\tTempo for files without one",
        "button\tAdvanced scan settings",
    ),
    (
        "number\tTempo for files without one",
        "button\tAdvanced scan settings",
    ),
    (
        "label\tApplies to the next Add library folder or Scan again.",
        "button\tAdvanced scan settings",
    ),
];

fn sample(id: u32, name: &str, group: &str) -> Sample {
    Sample {
        id,
        code: format!("PARITY{id}"),
        name: name.into(),
        bars: 1,
        group_name: group.into(),
        offset: 0,
        length: 0,
        frame_count: 75600,
        sample_rate: 44100,
        channels: 1,
        source_bpm: 140.0,
        wav_path: None,
        digest: None,
    }
}

/// Keep the baseline's cache summary independent of the owner's downloaded covers.
struct ParityCache {
    cache: CoverCache,
    /// Removes the cache folder when the test ends.
    _folder: mixjam_techno::test_folder::TestFolder,
}

impl ParityCache {
    fn new() -> Self {
        let folder = mixjam_techno::test_folder::TestFolder::new("mixjam-name-parity-covers");
        let cache = CoverCache::new(folder.to_path_buf(), CACHE_LIMIT_BYTES);
        let mut png = include_bytes!("../../assets/rail/album-review.png").to_vec();
        png.resize(200 * 1024, 0);
        for id in ["parity-first", "parity-second"] {
            cache.store(id, &png).unwrap();
        }
        assert_eq!(cache.usage(), (2, 400 * 1024));
        Self {
            cache,
            _folder: folder,
        }
    }
}

fn app(with_clips: bool, cache: &CoverCache) -> (egui::Context, MixJamApp) {
    let context = egui::Context::default();
    configure_style(&context);
    context.enable_accesskit();
    context.style_mut(|style| {
        style.animation_time = 0.0;
        style.scroll_animation = egui::style::ScrollAnimation::none();
    });
    let library = Arc::new(Library::fixture(vec![
        sample(1, "parity loop", "Loop"),
        sample(2, "parity drum", "Drum"),
        sample(3, "parity bass", "Bass"),
        sample(4, "parity voice", "Voice"),
    ]));
    let mut editor = mixjam_techno::engine::Editor::new(Project::default());
    if with_clips {
        for track in 0..4 {
            editor
                .place(track as u32 + 1, track, 0, TICKS_PER_BAR)
                .unwrap();
            editor
                .place(track as u32 + 1, track, 8 * TICKS_PER_BAR, TICKS_PER_BAR)
                .unwrap();
        }
    }
    let mut app = MixJamApp::from_session(
        Session::headless(library, editor.into_project()).unwrap(),
        "Name parity".into(),
        false,
    );
    app.capture.path = None;
    app.options = None;
    app.album_review.state.use_folder(
        Shelf::open_default().folder().map(Path::to_path_buf),
        cache.clone(),
    );
    app.session.set_theme_fixture(theme::current());
    // A default launch folds the lower panel (Starting module Sounds); the
    // walk opens it to reach the boards.
    app.set_layout(|layout| layout.boards = true);
    (context, app)
}

fn run(context: &egui::Context, app: &mut MixJamApp, events: Vec<egui::Event>) -> egui::FullOutput {
    context.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 1000.0))),
            events,
            focused: true,
            ..Default::default()
        },
        |ctx| app.draw(ctx),
    )
}

/// The `role<TAB>name` lines of one state, as the agent `ui` request names them.
fn names(context: &egui::Context, app: &mut MixJamApp, found: &mut BTreeSet<String>) {
    run(context, app, Vec::new());
    let output = run(context, app, Vec::new());
    let update = output
        .platform_output
        .accesskit_update
        .as_ref()
        .expect("Accessibility must be enabled for this test.");
    for node in agent::nodes(update) {
        let label = node.label.trim();
        if !label.is_empty() && !ALBUM_DATA.iter().any(|prefix| label.starts_with(prefix)) {
            let label = label.replace(mixjam_techno::application::APP_VERSION, "{version}");
            let label = count_free(&label);
            found.insert(format!(
                "{}\t{}",
                node.role,
                label.replace(['\n', '\t'], " ")
            ));
        }
    }
}

/// A name that counts the bundled reviews, with each count as `{albums}`: a
/// new review must not change the names.
fn count_free(label: &str) -> String {
    let count = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    if label
        .strip_prefix('+')
        .and_then(|rest| rest.strip_suffix(" more"))
        .is_some_and(count)
    {
        return "+{albums} more".into();
    }
    if label
        .strip_suffix(" albums")
        .and_then(|counts| counts.split_once(" / "))
        .is_some_and(|(shown, total)| count(shown) && count(total))
    {
        return "{albums} / {albums} albums".into();
    }
    label.to_owned()
}

fn key(key: egui::Key) -> Vec<egui::Event> {
    vec![egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]
}

/// Every name of every state that the agent baseline of phase 0 visited.
fn every_name() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let cache = ParityCache::new();

    let (context, mut empty) = app(false, &cache.cache);
    names(&context, &mut empty, &mut found);

    let (context, mut app) = app(true, &cache.cache);
    let section = |bar: u32, name: &str| mixjam_techno::engine::Section {
        start_tick: bar * TICKS_PER_BAR,
        name: name.into(),
    };
    app.session
        .edit(EditCommand::SetSections(vec![
            section(0, "Intro"),
            section(8, "Drop"),
        ]))
        .unwrap();
    names(&context, &mut app, &mut found);

    let clip = app.session.project().clips[0].id;
    app.selection.clip = Some(clip);
    app.selection.clips = [clip].into_iter().collect();
    names(&context, &mut app, &mut found);
    // What Shift+F10 sets on a selected clip.
    app.clip_menu.by_key = true;
    names(&context, &mut app, &mut found);
    run(&context, &mut app, key(egui::Key::Escape));
    app.selection.clip = None;
    app.selection.clips.clear();

    for lane in automation::Lane::ALL {
        app.score_tools.automation_lane = Some(lane);
        names(&context, &mut app, &mut found);
    }
    app.score_tools.automation_lane = None;
    for bus in 0..mixjam_techno::application::fx::BUSES {
        app.score_tools.return_lane = Some(bus);
        names(&context, &mut app, &mut found);
    }
    app.score_tools.return_lane = None;

    // With the Sounds panel folded, the score has room for the open overview.
    app.set_layout(|layout| layout.sounds = false);
    names(&context, &mut app, &mut found);
    app.set_layout(|layout| layout.sounds = true);
    app.claim(room::Panel::Boards);

    for module in BottomModule::ALL {
        app.boards.module = module;
        names(&context, &mut app, &mut found);
    }
    // Step synth with a source, as its former window was visited. At rest
    // the status bar gives the board's hint.
    app.selection.sample = Some(1);
    app.boards.module = BottomModule::StepSynth;
    let status = std::mem::replace(&mut app.status, DEFAULT_STATUS.into());
    names(&context, &mut app, &mut found);
    app.status = status;
    app.selection.sample = None;
    app.boards.module = BottomModule::Mixer;
    app.eq_track = Some(0);
    names(&context, &mut app, &mut found);
    // Visit the enabled Drive state to check its transfer description.
    let mut track = app.session.project().tracks[0].clone();
    track.drive.on = true;
    app.session
        .edit(EditCommand::SetTrack {
            index: 0,
            track: Box::new(track),
        })
        .unwrap();
    names(&context, &mut app, &mut found);
    app.eq_track = None;
    app.fx_deep_edit = Some(0);
    names(&context, &mut app, &mut found);
    app.fx_deep_edit = None;
    for kind in mixjam_techno::application::PedalKind::ALL {
        app.master_deep_edit = Some(kind);
        names(&context, &mut app, &mut found);
    }
    app.master_deep_edit = None;

    app.selection.sample = Some(1);
    let windows: [fn(&mut MixJamApp) -> &mut bool; 11] = [
        |app| &mut app.effects.open,
        |app| &mut app.sample_edit.open,
        |app| &mut app.stretch.open,
        |app| &mut app.album_review.open,
        |app| &mut app.help.main,
        |app| &mut app.help.effects,
        |app| &mut app.help.step_synth,
        |app| &mut app.help.sample_edit,
        |app| &mut app.help.stretch,
        |app| &mut app.help.master,
        |app| &mut app.help.fx_returns,
    ];
    for window in windows {
        *window(&mut app) = true;
        names(&context, &mut app, &mut found);
        *window(&mut app) = false;
    }

    for page in options::Page::ALL {
        app.options = Some(options::OptionsWindow::new(&app.session, page));
        names(&context, &mut app, &mut found);
    }
    app.options = None;

    app.files.pending_action = Some(PendingAction::New);
    names(&context, &mut app, &mut found);
    app.files.pending_action = None;
    app.files.path_prompt = Some(PathPrompt {
        request: FileRequest::ImportSound,
        open_token: None,
        text: String::new(),
        error: None,
        focused: false,
    });
    names(&context, &mut app, &mut found);
    app.files.path_prompt = None;
    app.sample_import.path = Some(PathBuf::from("parity.wav"));
    names(&context, &mut app, &mut found);
    found
}

#[test]
fn name_parity_every_baseline_name_still_exists_or_has_an_approved_rename() {
    let found = every_name();
    if std::env::var_os("MIXJAM_TECHNO_WRITE_UI_NAMES").is_some() {
        let text: String = found.iter().map(|line| format!("{line}\n")).collect();
        std::fs::write(BASELINE_PATH, text).unwrap();
        return;
    }
    let baseline: BTreeSet<&str> = BASELINE.lines().filter(|line| !line.is_empty()).collect();
    for (old, _) in RENAMED {
        assert!(
            baseline.contains(old),
            "Expired RENAMED entry no longer in ui-names.txt: {old}"
        );
    }
    let renamed: BTreeMap<&str, &str> = RENAMED.iter().copied().collect();
    let missing: Vec<String> = baseline
        .iter()
        .filter(|line| match renamed.get(*line) {
            Some(new) => !found.contains(*new),
            None => !found.contains(**line),
        })
        .map(|line| (*line).to_owned())
        .collect();
    assert!(
        missing.is_empty(),
        "{} accessible names from ui-names.txt are gone; give each a new home or an approved \
         rename:\n{}",
        missing.len(),
        missing.join("\n")
    );
}

#[test]
fn name_parity_states_are_deterministic() {
    assert_eq!(every_name(), every_name());
}
