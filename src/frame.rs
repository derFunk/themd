//! Decorative frames around the document, like the ANSI borders of `FILE_ID.DIZ` files.
//!
//! A frame is a picture of a complete small frame plus a few numbers that say where its
//! parts are: `left`/`right` columns and `top`/`bottom` rows form the border, the rest is
//! where the text goes. To fit any size, themd repeats the stretches marked in `tile_x`
//! (columns of the top and bottom edges) and `tile_y` (rows of the sides). Everything
//! outside those stretches, like a skull in a corner or a logo in the middle of the top
//! edge, is drawn once.
//!
//! ```toml
//! art = '''             # or: file = "skulls.ans"  (ANSI art with colours)
//! ╔═[ * ]═╗
//! ║       ║
//! ╚═══════╝
//! '''
//! fg = '''              # optional colours per cell: DOS colour digits 0-9, a-f
//! 9999c9999
//! '''
//! left = 1
//! right = 1
//! top = 1
//! bottom = 1
//! tile_x = [[1, 2], [7, 8]]   # repeat these columns; the "[ * ]" stays in the middle
//! ```

use std::{
    ops::Range,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, bail};
use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
};
use serde::Deserialize;

use crate::{
    ansiart,
    files::{self, Files},
    font::{Art, ArtCell},
    render::art_lines,
};

const BUILTIN: &[(&str, &str)] = &[
    ("skulls", include_str!("../frames/skulls.toml")),
    ("ivy", include_str!("../frames/ivy.toml")),
    ("simple", include_str!("../frames/simple.toml")),
    ("space", include_str!("../frames/space.toml")),
    ("hacker", include_str!("../frames/hacker.toml")),
    ("80s", include_str!("../frames/80s.toml")),
    ("alien", include_str!("../frames/alien.toml")),
    ("medieval", include_str!("../frames/medieval.toml")),
    ("ghosts", include_str!("../frames/ghosts.toml")),
    ("jungle", include_str!("../frames/jungle.toml")),
    ("grid", include_str!("../frames/grid.toml")),
    ("90s", include_str!("../frames/90s.toml")),
    ("disco", include_str!("../frames/disco.toml")),
];

/// Names of the frames that come with themd.
pub fn builtin_names() -> impl Iterator<Item = &'static str> {
    BUILTIN.iter().map(|(name, _)| *name)
}

#[allow(dead_code)] // name, author and licence are for people
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FrameFile {
    pub name: String,
    pub author: String,
    pub license: String,
    pub source: String,
    pub file: Option<String>,
    pub art: Option<String>,
    pub fg: Option<String>,
    pub bg: Option<String>,
    pub left: usize,
    pub right: usize,
    pub top: usize,
    pub bottom: usize,
    pub tile_x: Vec<[usize; 2]>,
    pub tile_y: Vec<[usize; 2]>,
    /// Empty columns between the frame and the text.
    pub padding: Option<usize>,
    /// Empty rows between the frame and the text, above and below.
    pub padding_y: Option<usize>,
    /// The frame is left out when less room than this remains for the text.
    pub min_text_width: Option<usize>,
}

pub struct Frame {
    pub name: String,
    grid: Vec<Vec<ArtCell>>,
    left: usize,
    right: usize,
    top: usize,
    bottom: usize,
    tile_x: Vec<Range<usize>>,
    tile_y: Vec<Range<usize>>,
    padding: usize,
    padding_y: usize,
    min_text_width: usize,
}

/// Loads a frame: a built-in name (`skulls`, `ivy`, `simple`) or a path to a frame `.toml`.
/// One entry of a theme's `frame.frames` list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameSpec {
    /// `"none"`: no frame from here on.
    None,
    /// A frame that comes with themd, such as `skulls`.
    Builtin(String),
    /// A path to a frame `.toml`: anything with a slash or ending in `.toml`.
    File(String),
}

impl From<&str> for FrameSpec {
    fn from(spec: &str) -> Self {
        if spec == "none" {
            Self::None
        } else if spec.contains(['/', '\\']) || crate::font::has_extension(spec, "toml") {
            Self::File(spec.into())
        } else {
            Self::Builtin(spec.into())
        }
    }
}

impl FrameSpec {
    /// Loads the frame; `None` for `"none"`. Relative paths are relative to `base_dir`.
    pub fn load(&self, base_dir: Option<&Path>, files: &dyn Files) -> Result<Option<Frame>> {
        match self {
            Self::None => Ok(None),
            Self::Builtin(name) => {
                let Some((name, src)) = BUILTIN.iter().find(|(n, _)| n == name) else {
                    let names: Vec<&str> = builtin_names().collect();
                    bail!(
                        "frame '{name}' not found (built-in frames: {}; or give a path to a frame .toml)",
                        names.join(", ")
                    );
                };
                parse(src, None, files)
                    .with_context(|| format!("built-in frame '{name}'"))
                    .map(Some)
            }
            Self::File(file) => {
                let path = match base_dir {
                    Some(dir) if Path::new(file).is_relative() => dir.join(file),
                    _ => PathBuf::from(file),
                };
                let src = files::read_string(files, &path).context("cannot read frame")?;
                parse(&src, path.parent(), files)
                    .with_context(|| format!("frame {}", path.display()))
                    .map(Some)
            }
        }
    }
}

/// Loads a frame by built-in name or path.
pub fn load(spec: &str, base_dir: Option<&Path>, files: &dyn Files) -> Result<Frame> {
    FrameSpec::from(spec)
        .load(base_dir, files)?
        .context("'none' is not a frame")
}

/// Parses a frame `.toml`; `dir` is where its `file` is looked up.
pub fn parse(src: &str, dir: Option<&Path>, files: &dyn Files) -> Result<Frame> {
    let def: FrameFile = toml::from_str(src)?;
    let mut grid = match (&def.file, &def.art) {
        (Some(file), None) => {
            let path = dir.map_or_else(|| PathBuf::from(file), |d| d.join(file));
            ansiart::parse(&files::read(files, &path)?)
        }
        (None, Some(art)) => {
            let rows = text_rows(art);
            let mut grid: Vec<Vec<ArtCell>> = rows.iter().map(|r| r.chars().map(ArtCell::plain).collect()).collect();
            paint(&mut grid, def.fg.as_deref(), |cell, c| cell.fg = Some(c)).context("fg")?;
            paint(&mut grid, def.bg.as_deref(), |cell, c| cell.bg = (c != 0).then_some(c)).context("bg")?;
            grid
        }
        _ => bail!("a frame needs either 'art' or 'file'"),
    };
    let width = grid.iter().map(Vec::len).max().unwrap_or(0);
    for row in &mut grid {
        row.resize(width, ArtCell::BLANK);
    }
    let height = grid.len();

    if def.left + def.right >= width || def.top + def.bottom >= height {
        bail!("left/right/top/bottom leave no room inside the {width}×{height} art");
    }
    let tiles = |ranges: &[[usize; 2]], lo: usize, hi: usize, what: &str| -> Result<Vec<Range<usize>>> {
        let mut out: Vec<Range<usize>> = ranges.iter().map(|[a, b]| *a..*b).collect();
        out.sort_by_key(|r| r.start);
        for (i, r) in out.iter().enumerate() {
            if r.start < lo || r.end > hi || r.is_empty() || out.get(i + 1).is_some_and(|n| n.start < r.end) {
                bail!("{what} {r:?} must be non-empty, not overlap, and lie within {lo}..{hi}");
            }
        }
        if out.is_empty() {
            out.push(lo..hi);
        }
        Ok(out)
    };
    Ok(Frame {
        name: def.name,
        tile_x: tiles(&def.tile_x, def.left, width - def.right, "tile_x")?,
        tile_y: tiles(&def.tile_y, def.top, height - def.bottom, "tile_y")?,
        grid,
        left: def.left,
        right: def.right,
        top: def.top,
        bottom: def.bottom,
        padding: def.padding.unwrap_or(1),
        padding_y: def.padding_y.unwrap_or(1),
        min_text_width: def.min_text_width.unwrap_or(40),
    })
}

/// The lines of a TOML multi-line string, without the line break after the opening quotes.
fn text_rows(art: &str) -> Vec<&str> {
    let art = art.strip_prefix('\n').unwrap_or(art);
    let mut rows: Vec<&str> = art.split('\n').map(|r| r.trim_end_matches('\r')).collect();
    while rows.last().is_some_and(|r| r.trim().is_empty()) {
        rows.pop();
    }
    rows
}

/// Applies a colour map: one hex digit (DOS colour) per cell, space or '.' for none.
fn paint(grid: &mut [Vec<ArtCell>], map: Option<&str>, set: impl Fn(&mut ArtCell, u8)) -> Result<()> {
    let Some(map) = map else { return Ok(()) };
    for (y, row) in text_rows(map).iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            if c == ' ' || c == '.' {
                continue;
            }
            let colour = c
                .to_digit(16)
                .ok_or_else(|| anyhow!("'{c}' at row {} column {} is not 0-9 or a-f", y + 1, x + 1))?;
            if let Some(cell) = grid.get_mut(y).and_then(|r| r.get_mut(x)) {
                set(cell, u8::try_from(colour).expect("a hex digit fits in a byte"));
            }
        }
    }
    Ok(())
}

/// Maps `target` positions onto source indices in `lo..hi`: fixed stretches once, tiles
/// repeated (and cut) to make up the length. `None` if the fixed parts alone are too long.
fn stretch(lo: usize, hi: usize, tiles: &[Range<usize>], target: usize) -> Option<Vec<usize>> {
    let tile_len: usize = tiles.iter().map(std::iter::ExactSizeIterator::len).sum();
    let fixed = (hi - lo) - tile_len;
    let mut room = target.checked_sub(fixed)?;
    let mut out = Vec::with_capacity(target);
    let mut pos = lo;
    for (i, tile) in tiles.iter().enumerate() {
        out.extend(pos..tile.start);
        // Share the room equally, so an ornament between two tiles stays in the middle.
        let share = room / (tiles.len() - i);
        room -= share;
        out.extend(tile.clone().cycle().take(share));
        pos = tile.end;
    }
    out.extend(pos..hi);
    Some(out)
}

impl Frame {
    fn width(&self) -> usize {
        self.grid.first().map_or(0, Vec::len)
    }

    fn height(&self) -> usize {
        self.grid.len()
    }

    /// Columns the frame takes away from the text, both sides together.
    pub fn overhead(&self) -> usize {
        self.left + self.right + 2 * self.padding
    }

    /// Whether the frame fits in `total` columns and leaves enough room for the text.
    pub fn fits(&self, total: usize) -> bool {
        let fixed_x: usize = (self.width() - self.left - self.right)
            - self.tile_x.iter().map(std::iter::ExactSizeIterator::len).sum::<usize>();
        total >= self.left + self.right + fixed_x && total >= self.overhead() + self.min_text_width
    }

    /// Only ASCII characters, so it can be used in ASCII mode.
    pub fn is_ascii(&self) -> bool {
        self.grid.iter().flatten().all(|c| c.ch.is_ascii())
    }

    /// Puts the frame around `lines`, which must be at most `total - overhead()` wide.
    /// Returns the framed lines and how many rows the frame added on top.
    pub fn wrap(
        &self,
        mut lines: Vec<Line<'static>>,
        total: usize,
        base: Style,
        palette: Option<&[Color; 16]>,
    ) -> (Vec<Line<'static>>, usize) {
        let blank = || std::iter::repeat_with(Line::default).take(self.padding_y);
        lines = blank().chain(lines).chain(blank()).collect();
        let w = self.width();
        let h = self.height();
        let cols = stretch(self.left, w - self.right, &self.tile_x, total - self.left - self.right)
            .unwrap_or_else(|| (self.left..w - self.right).collect());
        let edge = |row: usize| -> Line<'static> {
            let r = &self.grid[row];
            let cells: Vec<ArtCell> = r[..self.left]
                .iter()
                .chain(cols.iter().map(|&c| &r[c]))
                .chain(&r[w - self.right..])
                .copied()
                .collect();
            single(cells, base, palette)
        };

        let mut out: Vec<Line<'static>> = (0..self.top).map(edge).collect();
        // Short documents: fewer side rows than the art has; take them from the top.
        let rows = stretch(self.top, h - self.bottom, &self.tile_y, lines.len())
            .unwrap_or_else(|| (self.top..h - self.bottom).take(lines.len()).collect());
        let inner = total - self.overhead();
        let pad = " ".repeat(self.padding);
        for (line, row) in lines.into_iter().zip(rows) {
            let r = &self.grid[row];
            let mut spans = single(r[..self.left].to_vec(), base, palette).spans;
            spans.push(Span::raw(pad.clone()));
            let filler = inner.saturating_sub(line.width());
            let line_style = line.style;
            spans.extend(
                line.spans
                    .into_iter()
                    .map(|s| Span::styled(s.content, line_style.patch(s.style))),
            );
            spans.push(Span::raw(" ".repeat(filler) + &pad));
            spans.extend(single(r[w - self.right..].to_vec(), base, palette).spans);
            out.push(Line::from(spans));
        }
        out.extend((h - self.bottom..h).map(edge));
        (out, self.top + self.padding_y)
    }
}

fn single(cells: Vec<ArtCell>, base: Style, palette: Option<&[Color; 16]>) -> Line<'static> {
    art_lines(&Art { lines: vec![cells] }, base, palette)
        .pop()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: &str = r"
art = '''
+-[*]-+
|     |
:     :
+-----+
'''
left = 1
right = 1
top = 1
bottom = 1
tile_x = [[1, 2], [5, 6]]
tile_y = [[1, 3]]
padding = 0
padding_y = 0
min_text_width = 3
";

    fn plain(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect())
            .collect()
    }

    #[test]
    fn stretches_tiles_and_keeps_ornament_centred() {
        let frame = parse(BOX, None, &crate::files::Disk).unwrap();
        let body: Vec<Line> = ["abc", "de", "f", "g"].into_iter().map(Line::from).collect();
        let (lines, top) = frame.wrap(body, 11, Style::default(), None);
        assert_eq!(top, 1);
        assert_eq!(
            plain(&lines),
            [
                "+---[*]---+",
                "|abc      |",
                ":de       :",
                "|f        |",
                ":g        :",
                "+---------+"
            ]
        );
    }

    #[test]
    fn fits_needs_room_for_text() {
        let frame = parse(BOX, None, &crate::files::Disk).unwrap();
        assert!(frame.fits(5));
        assert!(!frame.fits(4));
        assert!(frame.is_ascii());
    }

    #[test]
    fn builtin_frames_parse_and_fit() {
        for name in builtin_names() {
            let frame = load(name, None, &crate::files::Disk).unwrap();
            assert!(frame.fits(80), "{name} doesn't fit 80 columns");
            let body = vec![Line::from("x"); 7];
            let (lines, _) = frame.wrap(body, 80, Style::default(), None);
            assert!(lines.iter().all(|l| l.width() == 80), "{name}: {:#?}", plain(&lines));
        }
    }

    #[test]
    fn colour_map() {
        let frame = parse(
            "art = '''\nab\ncd\nef\n'''\nfg = '''\n1.\n'''\nleft = 1\nright = 1\ntop = 1\nbottom = 1\n",
            None,
            &crate::files::Disk,
        );
        assert!(frame.is_err(), "left = right = 1 leaves no room in 2 columns");
        let frame = parse(
            "art = '''\nabc\nd e\nfgh\n'''\nfg = '''\n1.f\n'''\nleft = 1\nright = 1\ntop = 1\nbottom = 1\n",
            None,
            &crate::files::Disk,
        )
        .unwrap();
        assert_eq!(frame.grid[0][0].fg, Some(1));
        assert_eq!(frame.grid[0][1].fg, None);
        assert_eq!(frame.grid[0][2].fg, Some(15));
    }
}
