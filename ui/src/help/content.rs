//! The manual's text: one list of blocks for each page.

/// One part of a page.
pub(super) enum Block {
    Heading(&'static str),
    /// Short facts, one to a line.
    Facts(&'static [&'static str]),
    /// Numbered steps of one task.
    Steps(&'static [&'static str]),
    /// An action, the keys that do it, and a short note.
    Keys(&'static [(&'static str, &'static [&'static str], &'static str)]),
    /// A term and what it means.
    Terms(&'static [(&'static str, &'static str)]),
}
use Block::*;

/// The knob keys that every tool shares.
pub(super) const KNOBS: Block = Keys(&[
    ("Adjust", &["Arrows"], "or drag, or turn the wheel"),
    (
        "Fine steps",
        &["Shift"],
        "while dragging or pressing an arrow",
    ),
    (
        "Exact value",
        &[],
        "Click the value, type, then press Enter",
    ),
    ("Default", &[], "Double-click the knob"),
]);

pub(super) const SHORTCUTS: &[Block] = &[
    Heading("Song"),
    Keys(&[
        ("New song", &["Ctrl+N"], ""),
        ("Open", &["Ctrl+O"], "MIX, MIXJAM, or JSON"),
        ("Recent files", &["Ctrl+Shift+O"], "the last ten songs"),
        ("Save", &["Ctrl+S"], "MIXJAM"),
        ("Save as", &["Ctrl+Shift+S"], "a new file"),
        ("Undo", &["Ctrl+Z"], ""),
        ("Redo", &["Ctrl+Shift+Z", "Ctrl+Y"], ""),
        ("All commands", &["Ctrl+K"], "everything the app can do"),
    ]),
    Heading("Playback"),
    Keys(&[
        ("Play / pause", &["Space"], ""),
        ("Seek", &[], "Click a bar number"),
        ("Loop", &[], "Drag across the bar ruler"),
        (
            "Audio capture",
            &["F12"],
            "saves the last 30 seconds of playback",
        ),
    ]),
    Heading("Clips"),
    Keys(&[
        (
            "Place sound",
            &[],
            "Drag it to a track, or select it and click a track",
        ),
        ("Preview", &[], "Double-click a sound or clip"),
        (
            "Move / copy",
            &["Shift", "Alt"],
            "drag a clip; Shift or Alt copies it",
        ),
        ("Fine snap", &["Ctrl"], "while dragging: sixteenth notes"),
        (
            "Select group",
            &["Shift"],
            "click clips, or drag an empty area",
        ),
        ("Select all", &["Ctrl+A"], ""),
        ("Duplicate", &["Ctrl+D"], "to the bars that follow"),
        ("Delete", &["Delete"], ""),
        ("Clip menu", &["Shift+F10"], "or right-click a clip"),
    ]),
    Heading("By keyboard"),
    Keys(&[
        ("Next control", &["Tab"], ""),
        ("Choose a sound", &["Arrows"], "in the sound list"),
        (
            "Place sound",
            &["Enter"],
            "on a sound: the recording track, at the playhead",
        ),
        ("Cancel placing", &["Esc"], ""),
        ("Choose a clip", &["Arrows"], "in the lanes"),
        ("Move a clip", &["Alt+Arrows"], "a bar or a track"),
        ("Nudge a clip", &["Ctrl+Alt+Arrows"], "a sixteenth"),
        ("Preview clip", &["Enter"], ""),
        ("Adjust control", &["Arrows"], "on a fader, knob, or slider"),
        ("Switch", &["Space"], "M, S, L, and R"),
    ]),
    Heading("View"),
    Keys(&[
        (
            "Maximise",
            &["F"],
            "hides the side and lower panels; F restores them",
        ),
        ("Help", &["F1"], "opens and closes this window"),
        ("Visualizer", &["F9"], "opens and closes its window"),
    ]),
    Facts(&[
        "Ctrl shortcuts work from any control except a value being typed.",
        "Space plays when no control has focus, or when a dial, a fader, or the lanes have it.",
    ]),
];

pub(super) const ARRANGE: &[Block] = &[
    Heading("Place sounds"),
    Facts(&[
        "Drag a sound to a track, or select a sound and click a track. A song has up to 64 tracks.",
        "An outline shows where the sound lands. Esc, or a click on a clip, ends click placement.",
        "Tab to the sound list. Up and Down move one sound. Left and Right move one column.",
        "Press Enter to place the selected sound on the recording track at the playhead.",
        "Double-click a sound or a clip to preview it.",
    ]),
    Heading("Edit clips"),
    Facts(&[
        "Drag a clip to move it; Shift-drag or Alt-drag copies it. Hold Ctrl for sixteenth-note positions.",
        "Shift-click clips, or drag across an empty area, to select a group. Delete removes the selection.",
        "Ctrl+D copies the selected clips to the bars that follow.",
        "Right-click a clip, or press Shift+F10, for exact gain, trim, length, fades, and pitch, and for Preview, Duplicate, and Delete. A missing sound also offers Resolve manually.",
        "In the lanes, arrows choose a clip, Alt+arrows move it by a bar or a track, and Ctrl+Alt+arrows by a sixteenth. Enter previews it.",
    ]),
    Heading("Playback and loop"),
    Facts(&[
        "Space plays and pauses. Click a bar number to seek. Drag across the bar ruler to loop.",
        "Follow, beside Zoom, keeps the playhead in view. Turn it off to move through the song freely during playback.",
        "Drag Zoom, or turn the wheel over it, to zoom the timeline.",
    ]),
    Heading("Sections"),
    Facts(&[
        "Sections are named parts, such as Intro or Break. Each shows as a line across the lanes, with its name on the bar ruler, and lasts until the next one.",
    ]),
    Steps(&[
        "Double-click the bar ruler where the section starts.",
        "Type the name.",
        "Press Enter. Esc keeps the old name.",
    ]),
    Facts(&[
        "Double-click a name to rename it; right-click it to rename or delete it.",
        "With sections shown, Loop loops the section at the playhead. Sections, beside Follow, hides them.",
    ]),
    Heading("Boards and view"),
    Facts(&[
        "Click the track number to select the recording track. Click the lane name to open channel processing in the Inspector. Each lane also has Mute, Solo, and pan.",
        "Mixer, Mastering, FX returns, and Step synth in the tool rail show their board in the lower panel. Choose one again to fold the panel. Drag the divider above the panel to resize it.",
        "F hides the tool rail, the Sounds panel, the Inspector, and the lower panel. F again restores them.",
    ]),
];

pub(super) const AUTOMATION: &[Block] = &[
    Facts(&[
        "Choose a lane in the Automation menu above the arrangement. The lane shows on every track. Off returns to editing clips.",
    ]),
    Terms(&[
        (
            "Every track",
            "Volume (dB over the fader), Pan, Filter, Compression, Pitch, Repeat, and Repeat gate.",
        ),
        (
            "Sends",
            "FX 1 send to FX 4 send, each named after the effect on its bus.",
        ),
        (
            "Returns",
            "FX 1 return to FX 4 return: one line across the song.",
        ),
    ]),
    Heading("Points"),
    Keys(&[
        ("Add", &[], "Click the lane"),
        ("Move", &[], "Drag the point"),
        ("Delete", &[], "Double-click or right-click the point"),
        (
            "Single ticks",
            &["Ctrl"],
            "while dragging; points snap to 1/16 bar",
        ),
    ]),
    Facts(&[
        "Values move in a straight line between points. Repeat and Repeat gate move in steps.",
        "Compression sets how much of the track compressor is mixed in, from 0% to 100%. It applies while the compressor is on.",
        "The menu marks the current lane, and shows how many tracks have points on each lane, or how many points a return lane has.",
        "A ring around a knob in the Mixer means that a lane sets it during playback.",
    ]),
    Heading("Return lanes"),
    Facts(&[
        "A return lane runs from silence at the bottom, through 100% at the dashed line, to 200% (about +6 dB) at the top.",
        "While it has points, it replaces the Return knob of its bus. To throw a delay or a reverb, keep the return low and raise it on the last hit of a phrase.",
    ]),
];

pub(super) const RECORDING: &[Block] = &[
    Steps(&[
        "Choose the recording track in the selector beside Record. A free track becomes a new track.",
        "Press Record. Recording starts after a two-bar count-in.",
        "Press Stop.",
        "In the Recorded take window, Save take writes the take to a WAV file.",
    ]),
    Facts(&[
        "The take stays in memory until you save it. Before a new or opened song replaces it, the app asks whether to save it.",
        "Discarding a take asks once more, because it cannot be undone.",
    ]),
];

pub(super) const MIXER: &[Block] = &[
    Facts(&[
        "Mixer, in the tool rail, shows the vertical track strips under the arrangement as the main track mixer.",
        "Master stays in view while the tracks scroll.",
    ]),
    Heading("Level and pan"),
    Facts(&[
        "Gain runs from -inf dB (silence) to +12 dB; 0 dB is unity. Negative dB lowers the level; it does not invert polarity.",
        "Click a gain value to type an exact dB, then press Enter. Type -inf for silence.",
        "Unity, on the gain rail, sets 0 dB. Center, on the pan rail, resets the pan.",
        "The tapered fader gives 72% of its travel to -24 through +12 dB.",
    ]),
    Keys(&[
        ("Gain step", &["Arrows"], "0.5 dB"),
        ("Fine", &["Shift"], "0.1 dB, or fine dragging"),
        ("Silence", &["Home"], ""),
        ("+12 dB", &["End"], ""),
    ]),
    Heading("Outputs, Mute, and Solo"),
    Facts(&[
        "L and R switch each output. With both off, the track has no output.",
        "M mutes a track. S solos it: while any track is soloed, only soloed tracks play, and a muted track stays silent.",
        "The strip says why a silent track is silent: Muted, No output, or Solo elsewhere.",
        "The slashed-circle button reverses both channels' polarity without changing gain or pan. Amber means inverted; it stays set at silence.",
    ]),
    Heading("Channel window"),
    Facts(&[
        "EQ opens the track's channel window. The track passes its EQ, drive, compressor, and width, then its automation, fader, and pan, then its ducker and sends.",
        "The EQ has a low cut and a high cut at 12 dB per octave, a low shelf, two peaks with their Q, and a high shelf. Reset flattens every band. To tame harsh hi-hats, lower the high shelf.",
        "Drive adds harmonics, so a bass reaches small speakers. Below Focus the track stays clean; set it to about twice the bass's lowest note.",
        "The compressor evens out the level, for example the hits of a drum loop.",
        "Width: 0% is mono, 100% leaves the track as it is, and 200% doubles the stereo difference.",
        "The ducker lowers the track while its key track plays, for example a bass under the kick.",
        "A part that is off keeps its settings and leaves the track as it was. The EQ button lights when EQ, drive, compression, or ducking is on, or width differs from 100%.",
    ]),
    Terms(&[("Q", "The width of a peak band. A higher Q is narrower.")]),
    Heading("Sends and export"),
    Facts(&[
        "The four small knobs under the fader send the track, after its fader and pan, to FX 1 to FX 4.",
        "Bypass on the Master strip skips Trim and the optional pedals. The Limiter stays on.",
        "The Master strip's meter shows the output's true peak and the playback's highest one. OVER lights above -1 dBTP until you click it, here or on Mastering.",
        "Export tracks…, in the Mixer's toolbar, writes each track that plays, and each FX return that it feeds, to its own WAV file in a folder.",
        "A track's file holds the track after its EQ, automation, fader, pan, and outputs, without its sends; the FX returns hold the sends. The master pedalboard is left out.",
        "The files have the same length as the mix export. They contain the tracks and returns before Mastering and the Limiter.",
    ]),
];

pub(super) const MASTERING: &[Block] = &[
    Facts(&[
        "Mastering processes the whole mix after the tracks are summed. Open it with its button in the tool rail.",
        "The mix enters the Input unit, passes each pedal that is on from left to right, and leaves through the Output unit.",
        "Playback and export both use the board, so what you hear is what you export.",
    ]),
    Terms(&[
        (
            "dBFS",
            "Decibels below full scale. 0 dBFS is the loudest a file can hold.",
        ),
        (
            "dBTP",
            "True peak: the highest point of the wave between its samples.",
        ),
        (
            "LUFS",
            "Loudness as the ear hears it. -14 LUFS is a common streaming level.",
        ),
        ("VU", "A slow level meter. Here, 0 VU is -18 dBFS."),
    ]),
    Heading("Presets"),
    Facts(&[
        "Preset loads a factory board. Subtle, Revive, and Loud suit any finished mix, from a light polish to a loud master; the genre presets follow them.",
        "A preset sets every pedal and the order, turns the Booster pedals off, and ends at the Limiter with its ceiling at -1 dBTP.",
        "A preset keeps your Trim and the pedals' keys. One Undo restores the board before it.",
        "The selector reads Custom once you change a pedal. Songs save the board, not the preset's name.",
    ]),
    Heading("Input and Output"),
    Facts(&[
        "Trim sets the level into the board. The VU meter reads the trimmed mix; the mastering pedals work best near 0 VU. The peak lamps light at -1 dBFS.",
        "Momentary and short-term loudness follow the last 400 ms and 3 s. Integrated loudness and true peak cover the playback so far. The meters measure during playback.",
        "The green band marks -14 LUFS and the red line -1 dBTP. OVER lights when the true peak passes -1 dBTP, and stays lit until you click it.",
    ]),
    Heading("Pedals"),
    Facts(&[
        "The Limiter stays on. Use the switches on the other pedals to turn them on or off.",
        "Limiter Gain also controls the level in Player. Set Gain to Mute for silence.",
        "The Booster pedals reproduce the master effects of three original releases: a ten-band EQ, a compressor, and stereo wide. Their EQ bands show decibels; Drive, Speed, Gain, and Width use the original 0 to 1000 scale.",
    ]),
    Terms(&[
        ("Soft clip", "Rounds peaks off."),
        ("Tube", "Adds warm, mostly even harmonics."),
        ("Trim EQ", "Cleans up rumble, mud, and harshness."),
        (
            "Bus compressor",
            "Glues the mix. Its lamps show the gain reduction.",
        ),
        ("Maximizer", "Adds loudness under a fixed ceiling."),
        ("Lift EQ", "Adds weight and air."),
        ("Tape", "Adds saturation with a low-end bump."),
        ("Stereo imaging", "Sets the width and keeps the lows mono."),
        (
            "Multiband",
            "Holds the peaks of the lows, mids, and highs apart and lifts the sound under them.",
        ),
        (
            "Limiter",
            "Keeps the true peak under its ceiling. Its lamps show the gain reduction.",
        ),
    ]),
    Facts(&[
        "Key, on the Booster compressor, Bus compressor, Multiband, and Limiter, sets what the pedal listens to. Own is the mix; a track number is that track after its fader. A muted key is silent.",
        "The board status shows the active pedals' export delay. The application removes this delay from the exported sound.",
    ]),
    Heading("Order"),
    Facts(&[
        "Drag a pedal by its name to move it; near either end the row scrolls. The arrow buttons move a pedal one place. Each move is one Undo step.",
        "The Limiter cannot move. It always runs last, just before the Output unit, so no pedal can raise the peaks it holds.",
        "Select a pedal in the strip below the board to bring it into view.",
        "Select Edit on a pedal or double-click its entry in the strip. Mastering deep edit shows the pedal's full controls and the master meters.",
    ]),
    Heading("Bypass and songs"),
    Facts(&[
        "Bypass all skips Trim and the other pedals. The Limiter stays active during playback and export.",
        "Switching Bypass all during playback crossfades over 30 ms. Presets leave it as it is. The Mixer's Master strip has the same switch.",
        "If a song had its Limiter off, it opens with 0 dB Gain and the Limiter key set to Own.",
    ]),
    Heading("Knobs"),
    KNOBS,
    Facts(&["Changes apply while the song plays, and Undo restores them."]),
    Heading("Mastering deep edit"),
    Facts(&[
        "Mastering deep edit shows one pedal's full controls, its live scope, and Master telemetry. Reset in the header restores the selected pedal to defaults.",
        "EQs and saturations plot frequency or transfer curves; Bus compressor and Limiter plot gain reduction history; Multiband plots 3-band gain reduction; Stereo imaging plots an M/S vectorscope and correlation meter with Mono below.",
        "Bus compressor adds SC HPF (sidechain high-pass) and Mix (parallel blend). Limiter adds Transparent, Punchy, and Modern styles.",
        "To change Master playback oversampling (4x or Off for Soft clip, Tube, Maximizer, and Tape), press Ctrl+, for Options and open Audio.",
    ]),
];

pub(super) const FX_RETURNS: &[Block] = &[
    Facts(&[
        "FX returns, in the tool rail, shows the four FX buses that the Mixer's sends feed. The returns join the mix before the master pedalboard.",
    ]),
    Steps(&[
        "Choose Echoform Delay, Aetherform Reverb, or Emberform Drive for the bus.",
        "Load a preset.",
        "Set the main controls on the card. Select Edit to open all controls and meters in FX deep edit. Use FX 1 through FX 4 to change buses.",
    ]),
    Facts(&[
        "Sync sets the delay in note lengths at the song tempo. Link L/R lets the left control set both sides in Free and Sync modes.",
        "Turning Input off (Active in FX deep edit) stops new input and lets the tail ring on. Clear tail fades that bus over 12 ms. Clear all FX tails fades all the buses.",
        "Each effect's ducker lowers its repeats or tail while its input plays. Set Key to a track number, such as the kick's, to follow that track instead. A preset keeps the Key.",
        "Solo monitors only the selected returns during playback. Export uses the full mix.",
        "The limiter keeps each return below -1 dBFS during playback and below -1 dBTP in exports.",
        "In the Mixer, each return strip sets the return level and switches the Input and Limiter of its bus. Edit opens the bus here.",
    ]),
    Heading("Emberform Drive"),
    Facts(&[
        "Emberform Drive adds saturation beside the clean dry sound. Export compensates for the processing delay.",
        "Type sets the curve. Drive pushes the input into it. Level match compensates for the change in level. Asym adds even harmonics.",
        "Low cut and High cut set the band that it distorts, so a bass can keep a clean sub.",
    ]),
    Heading("Echoform Delay"),
    Facts(&[
        "Time L and Time R set delay times in ms or synced note lengths. Digital, Analog, and Tape shape feedback tone, while Ping-pong alternates echoes across stereo channels.",
        "Feedback, Low cut, High cut, Res, Smear, Drive, Rate, Depth, Width, Output, and Return tune the repeats alongside the Tap & Decay scope.",
    ]),
    Heading("Aetherform Reverb"),
    Facts(&[
        "Space (Room, Hall, Plate, Chamber) picks the room topology, and Tone (Natural, Vintage, Bloom) voices the tail. Early toggles initial reflections and Shimmer adds pitch-shifted feedback (+7, +12, +19, or +24).",
        "Pre-delay, Decay, Bass, Treble, Size, Late, Diffusion, and Density shape the Decay & Space curves alongside Tone, Modulation, Output, and Return.",
    ]),
    Heading("FX deep edit controls"),
    Facts(&[
        "FX deep edit uses one Active switch for each bus along with Solo, Limiter, Clear tail, and Reset. On compact windows, Post-Limiter Ducker folds to its summary bar until you click it.",
    ]),
];

pub(super) const WORKSPACE: &[Block] = &[
    Heading("Inspector"),
    Facts(&[
        "The Inspector, at the right of the score, shows what is selected. With nothing selected, it shows the song: its tempo, its length, a clip count for each category, and its sections.",
        "Click a lane name to see its channel processing. Click the EQ curve to open the channel EQ window. Click the lane name again to see the song. The Mixer holds the track's level, pan, outputs, and sends.",
        "One clip shows a picture of its length and fades, whose handles you can drag, and its fades, sound, and position as exact values. Several clips share the fade and sound values: a change sets them all, and a dash marks a value that differs.",
        "Click a section in the Inspector to scroll the score to it. Every change in the Inspector can be undone.",
    ]),
    Heading("Panels"),
    Facts(&[
        "Use the switches in the status bar to show or fold the workspace panels.",
        "When Sounds and the lower board cannot both fit, the one you opened last stays visible.",
        "Ctrl+K lists every command with its shortcut.",
    ]),
    Heading("Files"),
    Facts(&[
        "Open reads MIX, MIXJAM, and JSON songs. Save writes MIXJAM. Export writes a stereo WAV of the mix.",
        "F12 saves the last 30 seconds that playback sent to the audio device, with the song's state, to the diagnostics folder in the data folder. Press it while something sounds wrong.",
    ]),
];

pub(super) const STRETCH: &[Block] = &[
    Facts(&[
        "Original BPM describes the recording. Target BPM sets the result to 120, 125, 130, 135, 140, 160, or 180 BPM.",
        "A lower target makes the sound longer; a higher target makes it shorter. The readout under Target BPM shows the speed and the change in length.",
        "Pitch preservation is approximate and can change transients or add audible artifacts. Listen before saving.",
    ]),
    Heading("Controls"),
    Keys(&[
        (
            "Source sound",
            &[],
            "Pick a sound in the list at the top; type to search it.",
        ),
        (
            "Original BPM",
            &[],
            "The detected tempo. Change it only if the detection is wrong: click it to type, drag it, or use + and −; with Shift, 10 BPM.",
        ),
        (
            "Target BPM",
            &[],
            "Click or drag to a notch, turn the wheel, or press an arrow.",
        ),
        (
            "Reset",
            &[],
            "Use detected restores Original BPM. Double-click Target for 140 BPM.",
        ),
    ]),
    Facts(&[
        "Listen changes to Stop listening during preview. The status line reports processing, playback, errors, and a saved sound.",
        "Saving keeps the source and both tempos, so another version is one adjustment away.",
        "Esc closes the tool. It first closes an open list or cancels a value being typed.",
    ]),
];

pub(super) const EFFECTS: &[Block] = &[
    Facts(&[
        "Select a palette sound or a clip, then open Effect Studio. Listen previews the processed sound. Save sound writes a new WAV, adds it to Effect, and selects it.",
        "Filter, Modulation, Echo, Robotize, and Reverb each have a bypass switch beside their name. Turning a section off bypasses it without losing its settings.",
        "Distortion / output and presets adjust Warm, Acid, Fuzz, or Crush saturation, noise, and output volume. Reset restores all defaults.",
        "Cutoff, Modulation rate, and Color use logarithmic ranges. Echo delay is in beats; Tail mode picks Trim, Wrap loop, or Ring out.",
    ]),
    Heading("Knobs"),
    KNOBS,
    Facts(&[
        "The upper-left triangle collapses the window without changing its settings.",
        "Esc closes the tool after a focused value, list, or window above it has handled the key.",
        "The effects are the application's own algorithms.",
    ]),
];

pub(super) const STEP_SYNTH: &[Block] = &[
    Heading("Make a loop"),
    Steps(&[
        "Choose Sample, Synth or Drums under Source. Sample and Synth use \
         the same notes. Switching modes keeps both grids.",
        "Set Length and BPM. Click the grid to add notes or drum hits.",
        "Select Listen to hear the pattern. Select Save sound to make a WAV.",
    ]),
    Heading("Source"),
    Facts(&[
        "Source file… chooses a WAV file, or a PXD file: the compressed sound format of the original products. Palette sound uses the selected palette sound or clip.",
        "Start is where each note starts to read the source, in ms. Find start sets it to the source's first hit, so the notes play on the beat.",
        "A new source sets Start to its first hit and turns Loop source off; a loaded pattern keeps its own. Loop source repeats audio while a note sounds.",
    ]),
    Facts(&["Use Import details to check a missing palette sound."]),
    Heading("Listen and save"),
    Keys(&[("Listen / Stop", &["L"], "while the board shows")]),
    Facts(&[
        "Save sound writes a WAV to Step synth at the pattern's tempo.",
        "A pattern that would clip plays and saves turned down as a whole, and the status line says by how much.",
        "The pattern plays as a loop, so the echo and filter tails at its end come back at its start.",
        "Save sound also writes Name.pattern.json beside the WAV. Save pattern \
         writes only the editable file. Keep any source \
         and layer files with the pattern.",
    ]),
    Heading("Presets and kit changes"),
    Facts(&[
        "Use Preset above Source. The 15 presets set the source mode, sound \
         and effects. All keep your pitched notes.",
        "A drum preset sets the kit, Kit Bus and effects. If the kit stays \
         the same, each voice keeps its settings and sample.",
        "Try Tin Electro on a blank drum grid for a starter groove. Drum \
         presets skip the groove if you set a fixed cycle or edit any of \
         the 64 steps, including hidden hits and Filter mod.",
        "A kit change keeps the steps and cycles of matching voices. Hat \
         matches Closed hat. The new kit replaces voice settings and \
         sample layers. The status bar counts lost hits, including hidden \
         ones. Ctrl+Z restores them.",
    ]),
    Heading("Grid"),
    Facts(&[
        "The pattern has four bars of sixteen steps. The grid shows four, two, or one bar, as many as the board's width allows; the bar buttons bring a bar into view.",
        "25 pitch rows show +12 to -12 semitones around the octave in view, and the olive 0 row keeps the source pitch. The grid opens on the octave nearest the notes.",
        "The − and + keys beside the step ruler, or Page Up and Page Down, shift the rows by up to three octaves. A coral edge marks a note above or below them.",
        "The scale root is relative. A means the source pitch. In Synth, the left column of the grid shows the sounding pitch.",
        "Synth shows the sounding root first and the relative root in parentheses. C2 (A) means the source pitch is C2.",
        "A circle marks each row outside the scale. All pitches stay playable. New line replaces the whole loop in the selected scale.",
        "Click a pitch label to hear a note without editing the grid. \
         Drag a note's end to replace covered notes with ties.",
    ]),
    Heading("Notes"),
    Keys(&[
        (
            "Place / clear",
            &[],
            "Click a cell; click a note to clear it",
        ),
        ("Hold longer", &[], "Drag a note's last step sideways"),
        ("Accent", &["Shift"], "click a note, or use the Accent lane"),
        ("Slide", &["Alt"], "click a note, or use the Slide lane"),
        ("Velocity", &[], "Drag on the Velocity lane"),
        (
            "Select steps",
            &[],
            "Drag along the step ruler; lane edits then apply to all of them",
        ),
    ]),
    Facts(&[
        "Accent sets how much louder an accented note plays, up to 12 dB. Slide time sets how long a slide takes to reach the next pitch, from 1 to 1000 ms.",
        "Swing delays every second sixteenth, from 50% (straight) to 75%. With swing, a note on the beat sounds longer than one off the beat.",
        "Gate sets how much of its last step a note sounds for; a note that slides into the next ignores it. Every note ends with a short fade, so a cut does not click.",
    ]),
    Heading("Pattern"),
    Facts(&[
        "Length, under Pattern, sets how many steps repeat; drag its end marker on the ruler. The steps after it keep their notes.",
        "Outside loop means the step is after the loop end. Select Extend to include the rest of the bar without copying any notes.",
        "Select the step range in the toolbar to return to the selection. Deselect keeps your notes and hits.",
        "With steps selected, New line and New groove ask before replacing the loop or all voices. Cancel keeps the selection.",
        "×2 and ÷2 double and halve the length; ×2 repeats the loop into the new steps when they are empty.",
        "Copy to copies the viewed bar, the one picked last, onto the next bar. Fill copies it onto every bar, and Clear bar empties it. Clear, under Pattern, empties every bar.",
        "Notes and Effects, at the left of the top row, switch between the note grid and the pattern effects. While Listen plays, the strip beside them lights the playing step.",
        "Save pattern writes the draft and source path to JSON. Load keeps the viewed bar and uses the palette sound if the source is missing.",
        "The tempo choices are 120, 125, 130, 135, 140, 160, and 180 BPM. A loaded tempo between them moves to the nearest one, and the status line says so.",
        "In Drums, bar commands skip repeats and hidden steps of fixed \
         cycles. Clear resets all 64 steps in the active grid, including \
         Filter mod. It keeps the sound settings.",
    ]),
    Heading("Synth mode and envelopes"),
    Facts(&[
        "Synth plays Saw, Sq (square) or Tri (triangle) without a WAV. \
         Set Octave from -2 to +2. Sub adds a square wave one octave lower.",
        "Osc 2 mixes a second oscillator with the same waveform. Set \
         Detune from -50 to +50 cents. Set Osc 2 to 0% to turn it off.",
        "Amp decay fades each phrase. At 0 the level holds. Turn on \
         Filter in Effects. Filter env sweeps the cutoff up or down. \
         Accents increase the sweep. Env decay sets its duration.",
    ]),
    Heading("Drum voices"),
    Facts(&[
        "Choose a kit under Drums. The five kits work without a WAV. \
         New groove replaces the active cycle of every voice, even when steps are selected.",
        "Shift-click a hit to turn its accent on or off.",
        "Click to add or remove a hit. Drag from an empty cell to paint \
         hits or from a hit to erase. Right-click to clear. A taller mark \
         means higher velocity. A bright top edge marks an accent.",
        "Select a voice name to edit its sound and lanes. M mutes it and \
         S solos it. The play key beside the name auditions one hit \
         without changing the pattern or interrupting the song.",
        "Selected Voice sets Level, Pan, Tune, Decay and Distortion. \
         Kit Bus affects all voices.",
    ]),
    Terms(&[
        ("Tin Soldier", "Adjust Snap on a voice or Drive on the kit."),
        ("Soft Thunder", "Set Punch on a voice or compress the kit."),
        (
            "Twin Engine",
            "Blend goes from synth at 0% to sample at 100%. Voice sample… \
             opens a WAV or PXD. Find start locates its first hit. Clear \
             sample restores the built-in layer and resets Start.",
        ),
        ("Gray Ghost", "Use Compression and Lo-Fi on the kit."),
        (
            "Dusty Mosaic",
            "Add Noise to a voice. Here and on Gray Ghost, Lo-Fi enables \
             Bits and Rate. Turning it off keeps both values.",
        ),
    ]),
    Heading("Drum cycles"),
    Facts(&[
        "Cycle sets a voice to repeat every 1 to 64 steps. Editing a dim \
         repeat changes the original hit. Follow length makes the voice \
         follow Length again.",
        "Listen and Save sound end the drum loop at the first bar boundary \
         where Length and all cycles finish together, up to 16 bars. Mute \
         and Solo keep the same loop length.",
        "If that takes longer, the loop ends when Length next meets a bar \
         boundary after every voice has played a full cycle. If Length \
         alone takes over 16 bars to align, the longest of Length and \
         the cycles rounds up to a whole bar.",
        "At Length 16, cycles of 7 and 11 steps give a 16-step loop. \
         A 17-step cycle gives a 32-step loop.",
    ]),
    Heading("Lanes"),
    Facts(&[
        "Click or drag on Accent or Slide. Open the Value lane list below \
         to change from Velocity to another lane. A dot marks a lane with \
         edits. In Drums all lanes except Filter mod edit one voice.",
        "Drag across the ruler to select steps. Drag in a value lane to \
         change them by the same amount. Hold Shift to set one value. A \
         coral dot marks mixed values. Click the ruler to clear the range.",
    ]),
    Terms(&[
        ("Velocity", "Set the level from 1% to 100%."),
        (
            "Probability",
            "Set the chance that an attack and its repeats play, from 0% \
             to 100%. Listen and Save sound use the same result. Reseed \
             tries new choices with the same percentages.",
        ),
        (
            "Micro-timing",
            "Move an attack by up to half a straight step after swing. \
             Negative values play earlier. Positive values play later.",
        ),
        ("Flam", "Add one to three softer attacks, F1 to F3."),
        (
            "Roll",
            "Play two to eight hits in a step, R2 to R8, including the \
             first hit. You can use Flam and Roll together.",
        ),
        (
            "Filter mod",
            "Move the Filter cutoff by up to three octaves either way, \
             even on rests and ties. This affects the whole kit in Drums. \
             Removing a note or hit keeps the cutoff edit.",
        ),
    ]),
    Heading("Tools"),
    Facts(&[
        "Check the target at the top. With no selection, Tools edits \
         the pitched loop or the selected drum voice over its cycle. \
         Filter mod stays on its steps.",
        "Shift, Reverse, Double time and Half time apply immediately. \
         Pitched notes also have Invert, Legato and Transpose by one \
         or twelve semitones.",
    ]),
    Terms(&[
        (
            "Euclidean",
            "Space Pulses across Steps. Rotation delays them.",
        ),
        ("Humanize", "Vary timing and velocity within the steps."),
        (
            "Variation",
            "Set Similarity to keep more or less of the pattern.",
        ),
        (
            "Vary expression",
            "Set Strength to vary expression. Pitches and cells stay put.",
        ),
        (
            "Stretch",
            "Fit the pattern, voice or selection to a new length.",
        ),
    ]),
    Steps(&[
        "Under Generate, select a tool and set its values.",
        "Select Preview to hear a temporary copy. Changing a value stops \
         the preview. Select Preview again to hear the change.",
        "Select Apply to keep the result as one edit. Cancel, Esc or a \
         click outside Tools stops the preview and keeps the original.",
    ]),
    Heading("Undo"),
    Facts(&[
        "With the pointer over the board, or the focus in it, Ctrl+Z takes back the board's last edit of a note, setting, effect, source, or load. Ctrl+Y or Ctrl+Shift+Z puts it back. Elsewhere they act on the song.",
        "The undo and redo keys in the top row do the same, and the status line names the edit.",
    ]),
    Heading("Keyboard"),
    Keys(&[
        (
            "Next control",
            &["Tab"],
            "reaches each control and the note grid",
        ),
        (
            "Grid cell",
            &["Arrows"],
            "the focused cell scrolls into view",
        ),
        ("First / last", &["Home", "End"], "steps in view that play"),
        ("Bar page", &["Ctrl+Left", "Ctrl+Right"], ""),
        ("Octave", &["Page Up", "Page Down"], ""),
        ("Place / clear", &["Space", "Enter"], "in the grid"),
        ("Step cursor", &["Left", "Right"], "on the ruler and lanes"),
        (
            "Select range",
            &["Shift+Left", "Shift+Right"],
            "on the ruler",
        ),
        (
            "Accent / Slide",
            &["Space", "Enter"],
            "toggles; Up or Down sets or clears",
        ),
        ("Velocity", &["Up", "Down"], "one level"),
        ("Value lane", &["Up", "Down"], "change the value by one"),
        ("Choose pitch", &["Up", "Down"], "on the pitch labels"),
        (
            "Audition",
            &["Space", "Enter"],
            "on a pitch or drum play key",
        ),
        ("Select step", &["Space", "Enter"], "on the ruler"),
        ("Move focus", &["Tab", "Shift+Tab"], "inside Tools"),
    ]),
    Facts(&[
        "Lane edits also apply to the selected notes. Esc first cancels an active value or list, or goes to a window above the board.",
        "The Step synth button in the tool rail folds the lower panel without changing the draft; choose it again to open the board.",
        "Resampling, source looping, and effects are the application's own algorithms.",
    ]),
];

pub(super) const SAMPLE_EDITOR: &[Block] = &[
    Facts(&[
        "Pick a sound in the list at the top, or select a palette sound or a clip. Listen previews the edit. Save edited sound writes a new WAV, adds it to Wave, and leaves the source unchanged.",
        "The waveform shows the whole sound. Drag a handle to move the start or the end of the range, or drag anywhere else to select a new range.",
        "Start time and End time set the range in seconds. The frame under each is exact: Start is the first frame that is kept, and End is the first frame that is left out.",
        "Pitch runs from -24 to +24 semitones and changes speed and length together: +12 is an octave up and half as long, -12 an octave down and twice as long.",
    ]),
    Heading("Controls"),
    Keys(&[
        (
            "Exact value",
            &["Enter"],
            "after you click a value and type",
        ),
        (
            "Time step",
            &["Shift"],
            "+ and − change 1 ms; with Shift, 10 ms",
        ),
        (
            "Pitch step",
            &["Shift"],
            "the buttons change 0.1 semitone; with Shift, one",
        ),
    ]),
    Facts(&[
        "The status line shows the length after pitch, or why editing is unavailable. A missing sound plays silence; resolve it in Import details.",
        "The upper-left triangle collapses the tool and keeps the edit. Esc closes the tool after a value being typed or a window above it has handled the key.",
    ]),
];

pub(super) const ALBUM_REVIEW: &[Block] = &[
    Facts(&[
        "Album Review is a library of deep-listening analyses of albums, and of your own albums and songs in the same form. Open it with Review in the tool rail.",
    ]),
    Heading("Find an album"),
    Facts(&[
        "Search finds titles, artists, and genre tags, and ignores accents.",
        "Artist filters show the albums of each selected artist. Genre filters show the albums that have every selected tag; a tag that would leave no album is disabled, and +N more shows the rest.",
        "Active filters show as chips. Clear filters removes them and the search. Sort by year, artist, title, or track count.",
    ]),
    Heading("Album page"),
    Facts(&[
        "Select a card to open its page: the metadata, the overview, the listening links, a timeline with one row per track, and the events of each track.",
        "Select a timeline row to go to its track.",
    ]),
    Heading("Covers and files"),
    Facts(&[
        "Display cover art downloads the covers into the cover cache of the data folder, up to 256 MB. Clear cover cache removes them.",
        "Reload reviews reads the reviews folder again after its files change.",
    ]),
];

pub(super) const VISUALIZER: &[Block] = &[
    Facts(&[
        "The Visualizer is a window of its own. It shows the live output of the master while the song plays. It never changes the song.",
    ]),
    Heading("Modes"),
    Terms(&[
        (
            "Analyzer",
            "The spectrum: the live trace, the average, the highest level (Max hold), and advice about the mix.",
        ),
        (
            "Sample",
            "The scenes of Party, with the name of the sound that each track plays.",
        ),
        (
            "Party",
            "60 landscapes and 45 tunnel, abstract and 3D scenes move with the music.",
        ),
    ]),
    Heading("Keys"),
    Keys(&[
        ("Choose a mode", &["1", "2", "3"], ""),
        ("Full screen", &["F11"], "or double-click the window"),
        ("Leave", &["Esc"], "full screen first, then the window"),
        ("Close", &["F9"], ""),
        ("Play / pause", &["Space"], ""),
        (
            "Reset",
            &["R"],
            "Analyzer: clears the live trace, the average, and Max hold",
        ),
        ("Freeze", &["F"], "Analyzer: holds the picture"),
        ("Change scene", &["[", "]"], "or the left and right arrows"),
    ]),
    Heading("Analyzer"),
    Facts(&[
        "Reset on Play clears the average and Max hold when playback starts. A seek keeps them. After Stop, the last picture stays.",
        "The slope control only tilts the picture. The advice always compares the measured average with the reference line.",
    ]),
    Terms(&[
        (
            "Resonance",
            "A narrow peak that stays above the sound around it.",
        ),
        ("Spiky", "A narrow high peak that short hits cause."),
        (
            "Tilt",
            "The full balance is brighter or darker than the reference.",
        ),
        ("Buildup", "A wide range is louder than the rest."),
    ]),
    Heading("Sample and Party"),
    Facts(&[
        "Select Abstract & 3D with Semantic timing to let the director choose scenes without landscapes.",
        "Auto-advance waits the configured Repeat cooldown (three minutes by default, in Options, Visualizer) before it repeats a landscape or passage.",
        "Before Auto-advance leaves a landscape, its gate lights up and the camera flies through it.",
        "A manual change starts on the next beat during playback, or at once during a transition.",
        "The scenes follow the sound that you hear, also through the delay of the audio device.",
        "Options, Visualizer sets the frame rate, film grain, frame blending, and the FPS counter.",
    ]),
];
