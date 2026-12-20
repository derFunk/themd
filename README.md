# themd

A Markdown viewer for the terminal that draws headings in **big BBS-style fonts**,
the way login screens looked on bulletin board systems in the 90s.

```sh
themd README.md
```

## Features

- Renders Markdown without the markup: no `#`, `**` or backticks on screen
- Big headings in TheDraw fonts (`.TDF`, with their colours), FIGlet fonts, or
  *bitmap fonts* drawn with block characters
- Themes in TOML that you can share, with fallback chains for fonts
- Decorative frames around the document, like the ANSI borders of FILE_ID.DIZ files
- Works over SSH: it only writes text and ANSI colour codes
- Plain ASCII mode for terminals without UTF-8
  - automatic when the locale is not UTF-8
  - or with `--ascii`
- [x] Tables, task lists, quotes and code blocks
- [x] Mermaid diagrams as line art (flowchart, sequence, class and state)
- [x] A default theme of your own (`--set-default`)
- [x] TheDraw block and colour fonts
- [x] TheDraw outline fonts, in one line style (double outside, single inside)
- [ ] The other TheDraw outline styles

## Install

macOS and Linux with Homebrew:

```sh
brew install derFunk/tap/themd
```

Or download a prebuilt binary for macOS, Linux or Windows from the
[releases page](https://github.com/derFunk/themd/releases).

From source, with Rust 1.88 or newer:

```sh
cargo install --git https://github.com/derFunk/themd
```

## Usage

| Command | What it does |
|:--|:--|
| `themd FILE.md` | Opens the viewer |
| `themd -t classic FILE.md` | Uses the *classic* theme |
| `cat FILE.md \| themd` | Reads from stdin |
| `themd -p FILE.md` | Prints instead of opening the viewer |
| `themd --list-themes` | Lists the themes |
| `themd --set-default bbs` | Makes *bbs* the theme when you leave out `-t` |
| `themd --fonts FONTS.TDF` | Shows every font in a TheDraw file |
| `themd --no-frame FILE.md` | Leaves out the theme's frame |
| `themd --demo -t bbs` | Shows a demo document, to try a theme |
| `themd --format svg FILE.md > page.svg` | Prints as SVG (a sharp "screenshot") or `html` |
| `themd --export-theme NAME` | Packs a theme and its fonts into `NAME.themd` |
| `themd --check-theme FILE.themd` | Checks a theme package and shows what it holds |
| `themd --install-theme FILE.themd` | Installs a theme package |

### Keys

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

Built-in themes (`themd --list-themes` shows them with your own):

| Theme | Look |
|---|---|
| `default` | Your terminal's own colours, no frame |
| `classic` | FIGlet headings |
| `bbs` | TheDraw colour font, VGA colours, skull frame |
| `space` | Ringed planet, rocket, astronaut and stars |
| `alien` | Flying saucer, alien head, green craters |
| `medieval` | Castle walls, shield, sword and helmet in gold and stone |
| `ghosts` | Sheet ghosts, bats, moon, tombstone and pumpkin |
| `jungle` | Step pyramid, Inca sun, gold step bands and vines |
| `hacker` | Green terminal window in falling digits |
| `grid` | Glowing nested neon lines |
| `80s` | Synthwave sunset, palm tree, neon grid floor |
| `90s` | Memphis squiggles, triangles and dots |
| `disco` | Mirror ball, spotlights, notes and a rainbow dance floor |

Each has a frame of the same name, which any theme can use.

Own themes go in `~/.config/themd/themes/<name>.toml`. A theme only needs the values it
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

> Font specs: `tdf:path/to/fonts.tdf` (add `#2` or `#Name` to pick a font in the file),
> `tdf:builtin`, `figlet:standard`, `figlet:path/to/font.flf`, and `bitmap:half`,
> `bitmap:quadrant`, `bitmap:braille`, `bitmap:full` (each with an optional `:bold`).
> Add `:small` for a 3×5 font, three rows high: `bitmap:half:small`. Braille is only two
> rows, but many terminals leave a gap between the rows that runs through the letters.
>
> Bitmap fonts take colour effects, with palette colours as hex digits `0`-`f`:
> `gradient=ecd5` (top to bottom), `rainbow=cebad9` (one colour per letter),
> `outline=a`, `hollow` (outline only) and `shadow=1`, e.g. `bitmap:half:bold:gradient=fb9:shadow=1`.

Code blocks get some room between their background and the code; set it in `[code]`:

```toml
[code]
padding = 2     # empty columns left and right (fewer in narrow windows)
padding_y = 1   # empty rows above and below
```

Colour fonts use the theme's 16-colour `palette`. The `bbs` theme uses the exact VGA
colours; `default` uses your terminal's own colour scheme.

See [`themes/default.toml`](themes/default.toml) for every setting.

### Default theme

Without `-t`, themd uses the theme in the `THEMD_THEME` variable. If that is not set
either, it uses the default theme you saved with `--set-default`, and else `default`:

```sh
themd --set-default bbs        # saved in ~/.config/themd/config.toml
themd --set-default default    # back to the standard look
```

`--set-default` takes the same names and paths as `-t`, and only saves a theme that loads.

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

See [`frames/`](frames) for the built-in frames.

### Sharing themes

A theme that brings its own fonts lives in a folder. Font paths in `theme.toml` are
relative to that folder:

```
~/.config/themd/themes/sunset/
  theme.toml
  fonts/sunset.tdf
  README.md, LICENSE
```

`themd --export-theme sunset` packs a theme into `sunset.themd`. It copies every font file
the theme uses into `fonts/` and every frame into `frames/`, rewrites the paths, and merges in the themes it extends (up
to a built-in one). Others install it with `themd --install-theme sunset.themd`.

Fonts are artwork with their own authors. Record who made each font and under which
licence you may pass it on, and only share fonts you are allowed to share:

```toml
[[fonts]]
file = "fonts/sunset.tdf"
author = "Your Name"
source = "https://example.com/sunset"
license = "CC-BY-4.0"
```

Installing a package runs nothing. themd only accepts theme, font, frame and text files,
refuses links and paths outside the theme folder, limits sizes, refuses control characters
(terminal escape codes) in text files, and checks that the theme loads from the package
alone (fonts and frames inside it, `extends` only a built-in theme) before it is put in
place. `--check-theme` runs the same checks without installing.

`theme.toml` in a package records the package `format` (currently 1). A themd that only
knows older formats refuses the package and asks for an update.

---

#### Building

```sh
cargo build --release
./target/release/themd README.md
```

##### License

MIT, see [LICENSE](LICENSE).

## Mermaid diagrams

Code blocks marked `mermaid` are drawn as diagrams, with box-drawing characters (or plain
ASCII with `--ascii`), in the theme's code block colours:

````markdown
```mermaid
graph LR
  A[Markdown] --> B[themd] --> C[Terminal]
```
````

```
┌──────────┐     ┌───────┐     ┌──────────┐
│ Markdown │────►│ themd │────►│ Terminal │
└──────────┘     └───────┘     └──────────┘
```

Flowcharts, sequence, class and state diagrams work. Other kinds, diagrams with a
mistake in them, and diagrams wider than the window stay code blocks, so nothing gets
lost. The drawing comes from [mmdflux](https://github.com/kevinswiber/mmdflux).
Build with `--no-default-features --features tui` to leave it out.

## Development

```sh
cargo fmt                              # formatting (rustfmt.toml)
cargo clippy --all-targets             # lints, including clippy::pedantic (see Cargo.toml)
cargo test                             # unit, snapshot, CLI and property tests
cargo llvm-cov --summary-only          # test coverage (cargo install cargo-llvm-cov)
```

- The code is a library (`src/lib.rs`) with a thin binary (`src/main.rs`). Environment
  variables are read once into `env::Env` and passed in, so tests never depend on your setup.
- Fonts, frames and themes are read through `files::Files`: `Disk`, or `Memory` for a
  package. `bundle::read` checks a package from its bytes and `Package::theme` loads it
  without touching the disk; `preview::demo` and `export::svg`/`export::html` turn it into a
  preview. That is everything a web service needs.
- The viewer and the binary sit behind the default `tui` feature. Without it the library
  has no terminal code and builds for WebAssembly:
  `cargo build --lib --no-default-features --target wasm32-unknown-unknown`.
- `tests/snapshots.rs` renders `tests/fixtures/sample.md` with every built-in theme at several
  widths. After a change you meant to make, check the diff and update the files in
  `tests/snapshots/` with `INSTA_UPDATE=always cargo test --test snapshots`
  (or `cargo insta review`).
- `tests/properties.rs` throws random input at the parsers and checks that no rendered line
  is ever wider than the window. `PROPTEST_CASES=20000 cargo test --release --test properties`
  runs a longer search.
- `tests/cli.rs` runs the binary with a clean environment and its own config folder.
