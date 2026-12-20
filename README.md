# themd

[![Release](https://github.com/derFunk/themd/actions/workflows/release.yml/badge.svg)](https://github.com/derFunk/themd/actions/workflows/release.yml)
[![crates.io](https://img.shields.io/crates/v/themd?logo=rust)](https://crates.io/crates/themd)
[![Latest release](https://img.shields.io/github/v/release/derFunk/themd?sort=semver)](https://github.com/derFunk/themd/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/derFunk/themd/total)](https://github.com/derFunk/themd/releases)
[![Homebrew](https://img.shields.io/badge/homebrew-derFunk%2Ftap-FBB040?logo=homebrew&logoColor=white)](https://github.com/derFunk/homebrew-tap)
[![Platforms](https://img.shields.io/badge/platform-macOS%20%7C%20Linux%20%7C%20Windows-lightgrey)](https://github.com/derFunk/themd/releases/latest)
[![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange?logo=rust)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Website](https://img.shields.io/badge/web-themd.sh-black)](https://themd.sh)

A Markdown viewer for the terminal that draws headings in big BBS-style fonts, the way
login screens looked on bulletin board systems in the 90s.

```sh
themd README.md
```

<p align="center">
  <img src="docs/screenshots/demo-bbs.png" width="640" alt="themd showing a document with the bbs theme: big colour headings, a skull frame, a list, a code block and a table">
</p>

themd hides the Markdown syntax. You don't see `#`, `**` or backticks, only the result:
headings in TheDraw or FIGlet fonts, lists, tables, code blocks and quotes, and an optional
ANSI art frame around the page. All of it is plain text and ANSI colour codes, so it works
in any terminal and over SSH.

## What you get

- Headings in TheDraw fonts (`.TDF`, with their own colours), FIGlet fonts, or bitmap
  fonts made of block characters. Bitmap fonts can have gradients, a rainbow, outlines
  and shadows.
- 13 built-in themes, from the plain `default` to `bbs`, `space`, `80s` and `disco`. Pick
  one with `-t`, or save your favourite with `--set-default`.
- Frames around the document, like the ANSI borders of old FILE_ID.DIZ files. In a narrow
  window themd picks a smaller frame or leaves it out.
- Mermaid flowcharts, sequence, class and state diagrams, drawn as line art.
- Themes of your own in a short TOML file. Pack a theme and its fonts into a `.themd` file
  and pass it on; installing one runs no code.
- `--publish` uploads a theme to the gallery on [themd.sh](https://themd.sh), and later
  versions of it, so a coding agent can make and update themes for you.
- SVG and HTML export, for a sharp screenshot of what you see in the terminal.
- An [ASCII mode](#ascii-mode) for terminals without UTF-8. It switches on by itself when
  the locale is not UTF-8, or you can ask for it with `--ascii`.

<p align="center">
  <img src="docs/screenshots/font-effects.png" width="640" alt="Three headings with bitmap font effects: a rainbow with a shadow, a gradient from white to red, and a hollow outline">
</p>

## Install

macOS and Linux with Homebrew:

```sh
brew install derFunk/tap/themd
```

macOS and Linux with the install script:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/derFunk/themd/releases/latest/download/themd-installer.sh | sh
```

Windows with winget:

```powershell
winget install derFunk.themd
```

The winget package is waiting for review at Microsoft. Until it is in, use the install
script below.

Windows with the install script, in PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/derFunk/themd/releases/latest/download/themd-installer.ps1 | iex"
```

You can also download a prebuilt binary from the
[releases page](https://github.com/derFunk/themd/releases/latest), or build it from
[crates.io](https://crates.io/crates/themd) with Rust 1.88 or newer:

```sh
cargo install themd
```

## Quick start

```sh
themd README.md               # open a file in the viewer
themd -t space README.md      # with another theme
themd --demo -t 80s           # try a theme on a demo page
themd --set-default bbs       # use bbs from now on
cat notes.md | themd          # read from stdin
```

Use the arrow keys or `j`/`k` to scroll, `n` to jump to the next heading and `q` to quit.

## Usage

| Command | What it does |
|:--|:--|
| `themd FILE.md` | Opens the viewer |
| `themd -t classic FILE.md` | Uses the *classic* theme |
| `cat FILE.md \| themd` | Reads from stdin |
| `themd -p FILE.md` | Prints instead of opening the viewer |
| `themd -p -w 100 FILE.md` | Prints at a width of 100 columns |
| `themd --list-themes` | Lists the built-in themes and your own |
| `themd --set-default bbs` | Makes *bbs* the theme when you leave out `-t` |
| `themd --demo -t bbs` | Shows a demo document, to try a theme |
| `themd --fonts FONTS.TDF` | Shows every font in a TheDraw file |
| `themd --no-frame FILE.md` | Leaves out the theme's frame |
| `themd --ascii FILE.md` | Uses ASCII characters only |
| `themd --format svg FILE.md > page.svg` | Prints as SVG (a sharp "screenshot") or `html` |
| `themd --export-theme NAME` | Packs a theme and its fonts into `NAME.themd` |
| `themd --check-theme FILE.themd` | Checks a theme package and shows what it holds |
| `themd --install-theme FILE.themd` | Installs a theme package |
| `themd --publish NAME` | Uploads a theme to the gallery on themd.sh |

When the output is not a terminal, for example in a pipe, themd prints instead of opening
the viewer.

### Keys in the viewer

| Key | Action |
|:--|:--|
| `↑` `↓` `j` `k` | Scroll one line |
| `Space` `PgDn` / `b` `PgUp` | Scroll one page |
| `n` `Tab` / `N` `Shift-Tab` | Next / previous heading |
| `g` / `G` | Top / bottom |
| `F` | Frame on / off |
| `r` | Reload the file |
| `q` | Quit |

## Themes

`themd --list-themes` shows the built-in themes and your own. On
[themd.sh](https://themd.sh) you can preview and download themes that others shared, and
upload your own.

<table>
  <tr>
    <td width="33%"><img src="docs/screenshots/theme-space.png" alt="space theme"><br><code>space</code>: ringed planet, rocket, astronaut and stars</td>
    <td width="33%"><img src="docs/screenshots/theme-medieval.png" alt="medieval theme"><br><code>medieval</code>: castle walls, shield, sword and helmet in gold and stone</td>
    <td width="33%"><img src="docs/screenshots/theme-80s.png" alt="80s theme"><br><code>80s</code>: synthwave sunset, palm tree, neon grid floor</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/theme-alien.png" alt="alien theme"><br><code>alien</code>: flying saucer, alien head, green craters</td>
    <td><img src="docs/screenshots/theme-ghosts.png" alt="ghosts theme"><br><code>ghosts</code>: sheet ghosts, bats, moon, tombstone and pumpkin</td>
    <td><img src="docs/screenshots/theme-jungle.png" alt="jungle theme"><br><code>jungle</code>: step pyramid, Inca sun, gold step bands and vines</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/theme-hacker.png" alt="hacker theme"><br><code>hacker</code>: green terminal window in falling digits</td>
    <td><img src="docs/screenshots/theme-grid.png" alt="grid theme"><br><code>grid</code>: glowing nested neon lines</td>
    <td><img src="docs/screenshots/theme-90s.png" alt="90s theme"><br><code>90s</code>: Memphis squiggles, triangles and dots</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/theme-disco.png" alt="disco theme"><br><code>disco</code>: mirror ball, spotlights, notes and a rainbow dance floor</td>
    <td><img src="docs/screenshots/theme-classic.png" alt="classic theme"><br><code>classic</code>: FIGlet headings</td>
    <td><img src="docs/screenshots/theme-default.png" alt="default theme"><br><code>default</code>: your terminal's own colours, no frame</td>
  </tr>
</table>

The `bbs` theme at the top of this page has a TheDraw colour font, the exact VGA colours
and a skull frame. Every theme comes with a frame of the same name, and any theme can use
any of these frames.

### Default theme

Without `-t`, themd uses the theme in the `THEMD_THEME` variable. If that is not set
either, it uses the default theme you saved with `--set-default`, and else `default`:

```sh
themd --set-default bbs        # saved in ~/.config/themd/config.toml
themd --set-default default    # back to the standard look
```

`--set-default` takes the same names and paths as `-t`, and only saves a theme that loads.

### Making your own theme

Put your theme in `~/.config/themd/themes/<name>.toml`. It only needs the values it
changes; everything else comes from the built-in `default` theme:

```toml
name = "sunset"

[heading.h1]
fonts = ["bitmap:half:bold", "figlet:standard"]
color = "#ff8000"
align = "center"
space_before = 2   # empty lines above the heading, on top of the usual one
space_after = 1    # and below it
```

Then run `themd -t sunset README.md`.

`fonts` is a fallback chain. themd uses the first font that can draw the whole heading
within the width, and plain styled text when none can. These font specs work:

| Spec | Font |
|:--|:--|
| `tdf:path/to/fonts.tdf` | A TheDraw font. Add `#2` or `#Name` to pick a font in the file |
| `tdf:builtin` | The TheDraw font that comes with themd |
| `figlet:standard`, `figlet:path/to/font.flf` | A FIGlet font |
| `bitmap:half`, `bitmap:quadrant`, `bitmap:braille`, `bitmap:full` | A bitmap font drawn with block characters |

Bitmap fonts take options, separated by colons:

- `:bold` for thicker letters, and `:small` for a 3×5 font that is three rows high
  (`bitmap:half:small`).
- Colour effects, with palette colours written as hex digits `0`-`f`: `gradient=ecd5`
  (top to bottom), `rainbow=cebad9` (one colour per letter), `outline=a`, `hollow`
  (outline only) and `shadow=1`. For example `bitmap:half:bold:gradient=fb9:shadow=1`.

Braille is only two rows high, but many terminals leave a gap between the rows that runs
through the letters.

Code blocks get some room between their background and the code. Set it in `[code]`:

```toml
[code]
padding = 2     # empty columns left and right (fewer in narrow windows)
padding_y = 1   # empty rows above and below
```

Colour fonts use the theme's 16-colour `palette`. The `bbs` theme uses the exact VGA
colours; `default` uses your terminal's own colour scheme.

[`themes/default.toml`](themes/default.toml) lists every setting.

### Frames

A theme can put a frame around the document. themd tries the frames in order and uses the
first one that fits; in a narrow window there is no frame at all:

```toml
[frame]
frames = ["skulls", "simple"]   # built-in: skulls, ivy, simple, or any built-in theme name (space, 80s, ...); or a path
color = "light_gray"            # for frame parts without a colour of their own
```

`--no-frame`, `THEMD_NO_FRAME=1` or `F` in the viewer switch it off.

A frame file is a picture of a small, complete frame, plus where its parts are.
`left`, `right`, `top` and `bottom` give the width of the border; `tile_x` and `tile_y` say
which columns and rows repeat to fit the window. Everything else, like a skull in a
corner or a logo in the middle of an edge, is drawn once. The picture can be text with an
optional colour map, or an ANSI file from an art editor (`.ans`, `.asc`, `.diz`, `.nfo`,
CP437 or UTF-8, with SAUCE):

```toml
file = "my-border.ans"   # or: art = '''…''' with fg = '''…''' (one DOS colour 0-f per cell)
left = 6
right = 6
top = 3
bottom = 3
tile_x = [[6, 20], [30, 44]]   # two stretches keep a logo between them centred
tile_y = [[3, 7]]
padding = 2                     # columns between frame and text
min_text_width = 40             # no frame if less room is left for the text
author = "You"
license = "CC0-1.0"
```

The built-in frames are in [`frames/`](frames).

### Sharing themes

A theme that brings its own fonts lives in a folder. Font paths in `theme.toml` are
relative to that folder:

```
~/.config/themd/themes/sunset/
  theme.toml
  fonts/sunset.tdf
  README.md, LICENSE
```

`themd --export-theme sunset` packs the theme into `sunset.themd`. It copies every font
file the theme uses into `fonts/` and every frame into `frames/`, rewrites the paths, and
merges in the themes it extends, up to a built-in one. Others install it with
`themd --install-theme sunset.themd`.

Fonts are artwork with their own authors. Record who made each font and under which
licence you may pass it on, and only share fonts you are allowed to share:

```toml
[[fonts]]
file = "fonts/sunset.tdf"
author = "Your Name"
source = "https://example.com/sunset"
license = "CC-BY-4.0"
```

Installing a package runs nothing. themd only accepts theme, font, frame and text files.
It refuses links, paths outside the theme folder and control characters (terminal escape
codes) in text files, and it limits sizes. Before the theme is put in place, themd checks
that it loads from the package alone: fonts and frames inside it, and `extends` only a
built-in theme. `--check-theme` runs the same checks without installing.

`theme.toml` in a package records the package `format` (currently 1). A themd that only
knows older formats refuses the package and asks you to update.

### Publishing themes

`themd --publish sunset` packs a theme and uploads it to the gallery on
[themd.sh](https://themd.sh). It also takes a `.themd` file. It needs an API token in the
`THEMD_TOKEN` variable. Sign in on [themd.sh/settings](https://themd.sh/settings) and click
Create token: the site makes a random token of 64 characters that starts with `themd_`
and shows it once.

```sh
export THEMD_TOKEN=themd_...
themd --publish sunset
```

The gallery keeps one theme per account and name, so publishing a theme you already
published adds a new version. Each upload needs a `version` in `theme.toml` that is a
[semantic version](https://semver.org) higher than the last one (`1.0.0`, then `1.0.1` or
`1.1.0`), and a recorded licence for every font and frame. Because themd checks this and
prints the server's reason when an upload is refused, a coding agent can create, publish
and update themes for you. `THEMD_SERVER` points it at another server, for testing.

## Mermaid diagrams

themd draws code blocks marked `mermaid` as diagrams, with box-drawing characters in the
theme's code block colours (or plain ASCII with `--ascii`):

````markdown
```mermaid
graph LR
  A[Markdown] --> B[themd] --> C[Terminal]
```
````

<p align="center">
  <img src="docs/screenshots/mermaid.png" width="560" alt="A flowchart and a sequence diagram drawn with box-drawing characters in the grid theme">
</p>

Flowcharts, sequence, class and state diagrams work. Other kinds, diagrams with a mistake
in them, and diagrams wider than the window stay code blocks, so you still see the source.
The drawing comes from [mmdflux](https://github.com/kevinswiber/mmdflux). Build with
`--no-default-features --features tui` to leave it out.

## ASCII mode

For terminals that can't show UTF-8, themd has an ASCII mode that uses nothing but plain
ASCII characters. It switches on by itself when the locale is
not UTF-8, and `--ascii` turns it on by hand:

```sh
themd --ascii README.md
```

Colours stay as they are. Headings use only the FIGlet fonts from the theme's list, and
fall back to the standard FIGlet font when the list has none, so they stay big. A frame
is only drawn if it is made of ASCII characters. Tables, lists, quotes and Mermaid
diagrams switch to `+`, `-`, `|` and `*`, and typographic characters are folded:
`–` becomes `-` and `ä` becomes `ae`.

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/demo-bbs.png" alt="The demo page in the bbs theme with UTF-8: TheDraw colour headings and a skull frame"></td>
    <td width="50%"><img src="docs/screenshots/ascii-bbs.png" alt="The same demo page with --ascii: FIGlet headings, ASCII bullets and table borders, no frame"></td>
  </tr>
  <tr>
    <td>UTF-8: <code>themd --demo -t bbs</code></td>
    <td>ASCII: <code>themd --demo -t bbs --ascii</code></td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshots/ascii-mermaid.png" width="560" alt="A flowchart and a sequence diagram drawn with plus signs, dashes and pipes in ASCII mode">
</p>

## Use as a library

themd is also a Rust library, so other terminal programs can print Markdown with themd
themes, such as release notes or a README pane in a TUI. Turn off the default features,
which only add the `themd` command and its viewer:

```sh
cargo add themd --no-default-features --features mermaid
```

```rust
let renderer = themd::Renderer::builder()
    .theme("bbs")   // built-in themes: themd::builtin_themes()
    .width(72)
    .build()?;
print!("{}", renderer.render_ansi("# Release notes\n\n- Faster\n- Shinier"));
```

`Renderer` turns Markdown into ANSI text (`render_ansi`), ratatui lines for your own
widgets (`render_lines`), HTML (`render_html`) or SVG (`render_svg`). The theme can be

- a built-in theme: `.theme("bbs")`, which reads nothing from the disk,
- found like `themd -t` finds it, including the user's own themes:
  `.theme_lookup(Env::from_process(), "mine")`,
- a `.themd` package from memory, for example a download from themd.sh:
  `.theme_package(bytes)`.

`.frame(false)`, `.color(false)` and `.ascii(true)` work like `--no-frame`,
`--color never` and `--ascii`. The library reads no environment variables on its own:
`themd::env::Env` has `no_color` and `utf8` if you want to follow `NO_COLOR` and the locale.
`set_width` lays the document out again after the terminal was resized.

`render_lines` returns `ratatui::text::Line` from the ratatui version themd uses, which
themd re-exports as `themd::ratatui`. Two examples show both uses:

```sh
cargo run --example print_ansi -- bbs
cargo run --example ratatui_paragraph
```

The API docs are on [docs.rs/themd](https://docs.rs/themd). Without default features the
library has no terminal code and also builds for WebAssembly.

## Building

```sh
cargo build --release
./target/release/themd README.md
```

## Development

```sh
cargo fmt                              # formatting (rustfmt.toml)
cargo clippy --all-targets             # lints, including clippy::pedantic (see Cargo.toml)
cargo test                             # unit, snapshot, CLI and property tests
cargo llvm-cov --summary-only          # test coverage (cargo install cargo-llvm-cov)
```

- The code is a library (`src/lib.rs`) with a thin binary (`src/main.rs`). Its public API
  is `Renderer` in `src/renderer.rs` and the documented modules; modules marked
  `#[doc(hidden)]` serve the binary and may change at any time.
- Environment variables are read once into `env::Env` and passed in, so tests never depend
  on your setup.
- Fonts, frames and themes are read through `files::Files`: `Disk`, or `Memory` for a
  package. `bundle::read` checks a package from its bytes and `Package::theme` loads it
  without touching the disk; `preview::demo` and `export::svg`/`export::html` turn it into a
  preview. That is everything a web service needs.
- The viewer and the binary sit behind the default `tui` feature. Without it the library
  has no terminal code and builds for WebAssembly:
  `cargo build --lib --no-default-features --target wasm32-unknown-unknown`.
- `--publish` sits behind the default `publish` feature, which adds the HTTPS client
  (ureq with rustls).
- `tests/snapshots.rs` renders `tests/fixtures/sample.md` with every built-in theme at several
  widths. After a change you meant to make, check the diff and update the files in
  `tests/snapshots/` with `INSTA_UPDATE=always cargo test --test snapshots`
  (or `cargo insta review`).
- `tests/properties.rs` throws random input at the parsers and checks that no rendered line
  is ever wider than the window. `PROPTEST_CASES=20000 cargo test --release --test properties`
  runs a longer search.
- `tests/cli.rs` runs the binary with a clean environment and its own config folder.
- Releases are built by [dist](https://axodotdev.github.io/cargo-dist/) from a version tag.
  After the release, `.github/workflows/publish-winget.yml` opens a pull request at
  `microsoft/winget-pkgs` for the new version. It needs a fork of `winget-pkgs` under the
  repository owner and a classic token with the `public_repo` scope in the secret
  `WINGET_TOKEN`.
- The screenshots in `docs/screenshots/` come from `themd --format svg`, turned into PNG
  with a headless browser.

## Changes

What changed in each version is in [CHANGELOG.md](CHANGELOG.md).

## Roadmap

- [x] Tables, task lists, quotes and code blocks
- [x] Mermaid diagrams as line art
- [x] A default theme of your own (`--set-default`)
- [x] Publish themes to the gallery from the command line (`--publish`)
- [x] TheDraw block and colour fonts
- [x] TheDraw outline fonts, in one line style (double outside, single inside)
- [x] A library API for other programs (`themd::Renderer`)
- [ ] The other TheDraw outline styles

## License

MIT, see [LICENSE](LICENSE). Fonts and frames in themes you install may come with their
own licences.
