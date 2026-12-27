# Development

## Contents

- [Toolchain and folders](#toolchain-and-folders)
- [Version](#version)
- [Checks](#checks)
- [Audio output verification](development/verification.md#audio-output-verification)
- [UI verification](development/verification.md#ui-verification)
- [Visual assets](#visual-assets)

[ARCHITECTURE.md](ARCHITECTURE.md) describes the application boundaries.
[DESIGN.md](DESIGN.md) describes the visual contract. The repository skills in
`.github/skills/` hold the agent procedures, for example the quality gate.

## Toolchain and folders

The build needs these items:

- Rust.
- The Visual Studio C++ build tools.
- The Windows SDK.

The checks also need Python and Node.js with npm. The application does not use
Node.js. Run `npm ci` once to install the pinned Markdown linter and the
duplication tool in the gitignored `node_modules/` folder.

The Windows frontend tests use an OpenGL 3.3 core context and `ffmpeg` on
PATH for [Visualizer verification](development/verification.md#visualizer-tests).
The headless test command below needs neither tool.

`tools/runtime/install-rust.ps1` installs Rust in `local-data/toolchain/`, and
does not change the user PATH. `tools/runtime/cargo.ps1` runs that toolchain.
`tools/runtime/install-quality-tools.ps1` adds the pinned measurement tools of
[Change measurements](#change-measurements) to it.
`tools/runtime/install-rust.ps1` and `tools/verify-ui.ps1` need PowerShell 7.

The repository holds the public files. The gitignored `local-data/` folder holds
the necessary private project data and tools. The gitignored `tmp/` folder holds
temporary files. If `local-data/research/PRODUCT.md` and
`local-data/research/COMPATIBILITY.md` exist, they are the product and
compatibility authorities. A clone works without them.

## Version

The status bar shows the application version at its right margin, with a `v`
prefix, for example `v1.222.0`. Select it to open the GitHub repository in the
default browser of the operating system. The link requests a new tab, and the
browser controls the tab or window placement.

The workspace `Cargo.toml` holds the baseline semantic version
(`major.minor.patch`). The backend exposes it as `APP_VERSION` from
`CARGO_PKG_VERSION`, and saved `.mixjam` songs record the same value. The build
and the installed application do not need Git.

Each push to `main` queues a release. The workflow in
`.github/workflows/release.yml` runs `tools/runtime/release_version.py` to
increment the minor version above the highest published GitHub Release.
It uses a higher version from `Cargo.toml` if one is set. Automatic version
selection skips tags that are already in use.

After the checks and packaging succeed, the workflow commits the updated
`Cargo.toml` and `Cargo.lock` to `main` and tags the same commit. It uses
the repository's `GITHUB_TOKEN` so this push does not start another release.
If a later push is waiting, the earlier build gets its own tag and the
later build updates `main`. The GitHub Release includes the installer,
portable archive, and `update-manifest.json`.

To match a published release locally, pull the version commit or check out
the release tag. Run `.\tools\runtime\cargo.ps1 build --release --locked`.
The launcher builds the executable if it is missing or its version differs
from the workspace version. For source changes at the same version, run
`.\run.ps1 -Build`.

`tools/runtime/cargo.ps1` runs `tools/runtime/prune-target.ps1` after a version
change or after 24 hours if no other Cargo or Rust build is active.
The pruner removes stale versioned workspace files in
`target/debug/incremental`, `target/debug/deps`,
`target/debug/build`, `target/debug/examples`, and `target/release`, while
keeping third-party dependency caches and `target/release/mixjam-techno.exe`.

## Checks

~~~powershell
.\tools\runtime\cargo.ps1 build --release --locked
.\tools\runtime\cargo.ps1 test --workspace --all-targets --locked
.\tools\runtime\cargo.ps1 -CargoArguments @('test','-p','mixjam-techno','-p','legacy-format','--all-targets','--no-default-features','--locked')
.\tools\runtime\cargo.ps1 -CargoArguments @('clippy','--workspace','--all-targets','--locked','--','-D','warnings')
.\tools\runtime\cargo.ps1 -CargoArguments @('clippy','-p','mixjam-techno','-p','legacy-format','--all-targets','--no-default-features','--locked','--','-D','warnings')
.\tools\runtime\cargo.ps1 -CargoArguments @('fmt','--all','--','--check')
python tools/check-rust-format.py
python -m unittest discover -s tools/tests -v
npm run lint:md
python tools/check-markdown-links.py
~~~

`npm run lint:md` runs markdownlint-cli2 on each Markdown file that Git tracks
or does not ignore. `.markdownlint-cli2.jsonc` holds the rules. Prose lines
have a maximum of 100 columns. Tables, code blocks, and headings have no limit.
`npm run lint:md:fix` corrects the issues that have an automatic fix.

`tools/check-markdown-links.py` checks the relative links in the same files.
Run `npm ci` first to install the pinned Markdown parser. A link fails if its
target does not exist, Git ignores it, or it is outside the repository. A link
to a local drive path also fails. A `#fragment` must match a GitHub heading
anchor or a custom HTML anchor in the target. A chat file (`SKILL.md`, `AGENTS.md`,
`CLAUDE.md`, `copilot-instructions.md`, or an agent, prompt, or instruction
file) must not link to a `#fragment`. The VS Code check of those files reads
the fragment as part of the file name. Link the file, and name the section in
the text.

The workspace has three packages:

- `mixjam-techno` in the repository root: the headless backend library.
- `mixjam-ui` in `ui/`: the native frontend library and the
  `mixjam-techno` executable.
- `legacy-format` in `crates/legacy-format/`: the legacy song reader.

To run only the UI tests, select the frontend package:
`-CargoArguments @('test','-p','mixjam-ui')`. The frontend tests use the
backend's `test-support` feature, which gives them a temporary data folder
and fixture setters. Only the `dev-dependencies` of `ui/Cargo.toml` enable it,
so a release build never contains it.

The format check passes some code that rustfmt does not format:

- Stable rustfmt keeps a statement as written if the statement cannot fit a
  line. An example is a statement with a long string literal.
- Rustfmt does not visit a file that the crate reaches only through
  `include!`.

`tools/check-rust-format.py` formats each tracked or new Rust file
separately, and reports each region that rustfmt skips. Thus it also checks a
file that only `include!` reaches. Split a long literal with `\` line
continuations, so each line fits in 100 columns.

The Python tests check these items:

- The Rust literal check of the format checker.
- The raster asset check.
- The Markdown link check.
- The song tools in `tools/song/`.
- The Album Review lookup tool in `tools/album-review/`, offline.
- The byte preservation of the pinned font assets through the Git line-ending
  conversion.
- The `.mixjam` projection (formats 8 through 30 to schema-4 JSON) in
  `tools/runtime/mixjam_song.py`.
- The change measurements of `tools/measure-change.py`.
- The target artifact pruner in `tools/runtime/prune-target.ps1`.

### MixChat checks

`tools/mixchat/` has its own packages, type check, and tests. After a change
there, run these commands from the repository root:

~~~text
npm ci --prefix tools/mixchat
npm run check --prefix tools/mixchat
npm test --prefix tools/mixchat
npm run test:page --prefix tools/mixchat
~~~

The [MixChat README](../tools/mixchat/README.md) describes them.

### Change measurements

Run this command to measure complexity and duplication on an uncommitted
change, without a coverage run:

~~~powershell
python tools/measure-change.py
~~~

When the owner explicitly invokes `run-quality-gate` for a full gate or
coverage run, unlock `cargo llvm-cov`. Pass `--lcov` to compute CRAP scores:

~~~powershell
$env:MIXJAM_ALLOW_LLVM_COV = '1'
.\tools\runtime\cargo.ps1 llvm-cov --workspace --all-targets --locked --lcov --output-path tmp/measure/lcov.info
python tools/measure-change.py --lcov tmp/measure/lcov.info
~~~

`tools/runtime/cargo.ps1` blocks `llvm-cov` unless `MIXJAM_ALLOW_LLVM_COV`
equals `1`.

| Tool | Pinned version | Measures |
| --- | --- | --- |
| cargo-llvm-cov | 0.9.2 | Explicit-only line coverage of the default run |
| rust-code-analysis-cli | 0.0.25 | The cyclomatic complexity of each function |
| jscpd | 5.4.3 | Copied token runs of 50 tokens or more in `src/` and `ui/src/` |

`tools/measure-change.py` compares the worktree with `HEAD`, and includes the
untracked Rust files. In default fast mode it checks cyclomatic complexity
against limit 10 and reports each jscpd clone with a changed line. With
`--lcov`, it computes `complexity² × (1 − coverage)³ + complexity` (limit 10).
It skips test files, `#[cfg(test)]` modules, and inline `#[cfg(test)]` items.
It warns if a changed file is newer than the coverage file. It exits 1 if it
finds an issue, Git cannot read the change, or a required tool or requested
coverage file is missing. Use `--base REV` to compare with a different revision.

## Visual assets

Visual assets are transparent PNGs, painted at one image pixel for each screen
pixel. Each asset has one prepared PNG size, for 100% display scaling, the only
scale in scope. Do not use SVG files or embedded SVG artwork in tracked and
non-ignored project files.

Run `python tools/assets/check-raster-assets.py` after asset or source changes,
and as part of the quality gate. The asset check obeys the Git ignore rules.
Original legacy archives and necessary dependency caches stay in the ignored
`local-data/` folder. Temporary files stay in the ignored `tmp/` folder.
