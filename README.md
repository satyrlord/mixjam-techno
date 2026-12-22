# MixJam Techno

MixJam Techno is a native Rust loop sequencer for Windows. With it, you can do
these tasks:

- Arrange WAV samples on up to 64 tracks at these BPM values: 120, 125, 130,
  135, 140, 160, or 180.
- Mix tracks with a channel strip (EQ, drive, compressor, stereo width,
  filter, and ducker) and four FX buses.
- Master them on a pedalboard, and export a stereo WAV.

The editor also opens MixJam v7 `.mixjam` projects and some legacy `.mix` song
formats. Album Review keeps deep-listening analyses of reference albums and of
your own songs, for you and for song-building agents.

## Windows downloads

Select the installer or the portable ZIP file from
[GitHub Releases](https://github.com/satyrlord/mixjam-techno/releases).
Both packages are unsigned. The installer installs the application for your
account. For the portable version, extract the ZIP file into a writable folder.
Keep the `assets` folder beside `mixjam-techno.exe`.

The installer keeps existing Album Review files on upgrade and uninstall.
For a portable upgrade, keep a copy of your edits in `assets\album-review`
before you replace that folder.

The 45 abstract and 3D scenes work without a download. To add the 60 landscapes
to the Visualizer, open **Options**, select **Updates**, then select
**Download 4K backdrops**. The application checks GitHub Releases on startup.
You can turn off **Check for updates on startup** on the same page.

To install the backdrops manually, follow these steps.

1. Select **Visualizer 4K backdrop pack** in the release notes. Releases can
   share a ZIP file when the images have not changed.
2. Extract it into `%LOCALAPPDATA%\MixJam Techno`. If you set
   `MIXJAM_TECHNO_DATA_DIR`, use that folder instead.
3. Check that `assets\visualizer\aurora.png` is in that folder.
4. Open the Visualizer again. If **Export MP4** is open, reopen it too.

## Build requirements

- Windows.
- Rust. `tools/runtime/install-rust.ps1` installs it in `local-data/toolchain/`,
  and does not change the user PATH.
- The Visual Studio C++ build tools and the Windows SDK.
- Python 3 and Node.js with npm for the checks. The song tools need Python 3.9
  or later and numpy.

## Build and run

Open `Start MixJam Techno.cmd`, or run this command from this folder:

~~~powershell
.\run.ps1
~~~

The launcher builds `target\release\mixjam-techno.exe` when it is absent, or
when its version is different from the version in `Cargo.toml`. To build again
after other source changes, use `-Build`, or build it yourself:

~~~powershell
.\tools\runtime\cargo.ps1 build --release --locked
~~~

MixJam Techno starts in the read-only **Player**. Select **Load** to open a
`.mix` or `.mixjam` song, then select **Play**. Player loads only the samples
that the song needs. [Player controls](docs/user-guide/interface.md#player)
include a live spectrum, a recent files playlist, a theme selector, and
the full Visualizer.

Select **Edit** to open the Editor. Playback continues while sample libraries
load in the background. The **Sounds** panel shows the progress. If you have
no song or samples, Options opens on **Libraries** after loading. Select
**Add library folder**, then select a folder of WAV files. To open it later,
select the **Options** gear on the status bar, or press **Ctrl+,**.
Then select **Libraries**. Settings, the scan cache,
and generated audio use `%LOCALAPPDATA%\MixJam Techno`. To use another writable
folder, set `MIXJAM_TECHNO_DATA_DIR`.

Select **Player** on the Editor status bar to return to the compact window.
Playback continues when you return with a saved song. If the song has
unsaved changes, you can save, discard, or stay in the Editor.

## Documentation

- [User guide](docs/USER-GUIDE.md): libraries, arrangement, the Mixer,
  Mastering, FX returns, sound tools, export, and songs from other programs.
- [Song format](docs/SONG-FORMAT.md): the `.mixjam` format and its versions.
- [Command line](docs/COMMAND-LINE.md): headless inspection, conversion, and
  render.
- [Album Review writing guide](docs/ALBUM-REVIEW-WRITING.md) and
  [research shortlist](docs/ALBUM-REVIEW-RESEARCH.md): the content rules of
  the reviews and the albums to review next.
- [Agent control](docs/AGENT-CONTROL.md): operate the window from a script or
  an AI agent.
- [Development](docs/DEVELOPMENT.md): the toolchain, the version number, the
  checks, and UI verification.
- [Architecture](docs/ARCHITECTURE.md) and [design](docs/DESIGN.md): the
  application boundaries and the visual contract.
- [Song tools](tools/song/README.md): Python tools that build, render, and
  measure songs.
- [MixChat](tools/mixchat/README.md): a local message room for the owner and the
  agents that work on the project.
