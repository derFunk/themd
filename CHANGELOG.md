# Changelog

All notable changes to themd. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and themd uses
[semantic versions](https://semver.org).

New changes go under "Unreleased". When a version is released, that heading becomes
the version number and date. The release workflow puts the section for the tagged
version on the GitHub release page.

## Unreleased

## [0.3.0] - 2026-12-20

### Added

- `themd::Renderer`, an API for using themd as a library in other programs. Build it
  with a theme and a width, then call `render_ansi`, `render_lines` (ratatui lines),
  `render_html` or `render_svg`. Themes can be built-in, found like `themd -t` finds
  them, or a `.themd` package in memory. Errors have their own type, `themd::Error`.
- `themd::ratatui` re-exports the ratatui version that `render_lines` uses.
- Examples: `print_ansi` and `ratatui_paragraph`.

### Changed

- Modules that only serve the `themd` command (fonts, frames, viewer, config, publishing)
  are hidden from the API docs and may change in any version.
- crates.io keywords and categories now also cover the library.

## [0.2.0] - 2026-12-20

### Added

- `--publish NAME` uploads a theme to the gallery on [themd.sh](https://themd.sh).
  It takes a theme name, a folder or a `.themd` file. Publishing a theme you already
  published adds a new version. It needs an API token from
  [themd.sh/settings](https://themd.sh/settings) in `THEMD_TOKEN`, a semantic
  `version` in `theme.toml` that is higher than the last one, and a licence for every
  font and frame. When the gallery refuses an upload, themd prints the reason and the
  published version, so a coding agent can fix `theme.toml` and try again.
- `--set-default THEME` saves your default theme in `~/.config/themd/config.toml`.
  `-t` and `THEMD_THEME` still win over it.
- Code blocks marked `mermaid` are drawn as line art: flowcharts, sequence, class and
  state diagrams. Other diagrams, broken ones and ones wider than the window stay
  code blocks.
- Install from crates.io with `cargo install themd`, and on Windows with
  `winget install derFunk.themd` once Microsoft has accepted the package.

### Changed

- themd needs Rust 1.88 or newer to build.
- Mermaid diagrams and `--publish` sit behind the default features `mermaid` and
  `publish`. `--no-default-features --features tui` builds without them.
- The README has screenshots of every built-in theme.

### Fixed

- A background colour in a frame or font no longer spills into the blank cells after
  it. A frame with a green banknote used to colour the whole top row.

## [0.1.0] - 2026-12-19

First release.

- Markdown in the terminal without the markup, in a scrolling viewer or printed
  with `-p`.
- Headings in TheDraw fonts (block, colour and outline in one line style), FIGlet
  fonts and bitmap fonts with gradients, outlines and shadows.
- 13 built-in themes and themes of your own in TOML, with frames around the page.
- Theme packages: `--export-theme`, `--install-theme` and `--check-theme`.
- SVG and HTML export with `--format`, and an ASCII mode for terminals without UTF-8.
- Install with Homebrew, the install scripts or a prebuilt binary.

[0.3.0]: https://github.com/derFunk/themd/releases/tag/v0.3.0
[0.2.0]: https://github.com/derFunk/themd/releases/tag/v0.2.0
[0.1.0]: https://github.com/derFunk/themd/releases/tag/v0.1.0
