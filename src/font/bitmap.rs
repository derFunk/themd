//! Bitmap fonts drawn with block characters. The pixels come from the public-domain
//! `font8x8` glyphs, or from a small 3×5 font drawn for themd (CC0) that fits small
//! headings into three rows; PSF, BDF and raw VGA fonts can plug in here later.

use anyhow::{Result, bail};
use font8x8::{BASIC_FONTS, LATIN_FONTS, UnicodeFonts};

use super::{Art, ArtCell, BigFont};

/// How many pixels share one terminal cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockMode {
    /// One pixel is `██`: two columns, one row.
    Full,
    /// 1×2 pixels per cell: `▀ ▄ █`.
    Half,
    /// 2×2 pixels per cell: `▘ ▝ ▖ ▗ …`.
    Quadrant,
    /// 2×4 pixels per cell: Braille dots.
    Braille,
}

pub struct BitmapFont {
    mode: BlockMode,
    bold: bool,
    /// The 3×5 font instead of the 8×8 one.
    small: bool,
    effects: Effects,
}

/// Colour effects, in DOS palette indexes (0-15) like TheDraw colour fonts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Effects {
    /// Colours from top to bottom, spread over the letter height.
    gradient: Vec<u8>,
    /// One colour per letter, repeating.
    rainbow: Vec<u8>,
    /// A line around each letter.
    outline: Option<u8>,
    /// Only the outline: the letters themselves stay empty.
    hollow: bool,
    /// A shadow one pixel down and to the right.
    shadow: Option<u8>,
}

impl Effects {
    fn any(&self) -> bool {
        *self != Self::default()
    }
}

/// The colour of a set pixel: a palette index, or `None` for the heading's colour.
type Ink = Option<u8>;

fn colours(name: &str, value: &str) -> Result<Vec<u8>> {
    let list: Option<Vec<u8>> = value
        .chars()
        .map(|c| c.to_digit(16).and_then(|d| u8::try_from(d).ok()))
        .collect();
    match list {
        Some(list) if !list.is_empty() => Ok(list),
        _ => bail!("{name}= takes palette colours as hex digits 0-f, such as {name}=dc5"),
    }
}

fn colour(name: &str, value: &str) -> Result<u8> {
    match colours(name, value)?.as_slice() {
        [one] => Ok(*one),
        _ => bail!("{name}= takes one palette colour, a hex digit 0-f"),
    }
}

/// 3×5 capitals, digits and punctuation, one row per byte, bit 0 on the left. Lower-case
/// letters use the capitals: at five pixels, small capitals read better.
const SMALL: &[(char, [u8; 5])] = &[
    (' ', [0; 5]),
    ('A', [0b010, 0b101, 0b111, 0b101, 0b101]),
    ('B', [0b011, 0b101, 0b011, 0b101, 0b011]),
    ('C', [0b110, 0b001, 0b001, 0b001, 0b110]),
    ('D', [0b011, 0b101, 0b101, 0b101, 0b011]),
    ('E', [0b111, 0b001, 0b011, 0b001, 0b111]),
    ('F', [0b111, 0b001, 0b011, 0b001, 0b001]),
    ('G', [0b110, 0b001, 0b101, 0b101, 0b110]),
    ('H', [0b101, 0b101, 0b111, 0b101, 0b101]),
    ('I', [0b111, 0b010, 0b010, 0b010, 0b111]),
    ('J', [0b100, 0b100, 0b100, 0b101, 0b010]),
    ('K', [0b101, 0b101, 0b011, 0b101, 0b101]),
    ('L', [0b001, 0b001, 0b001, 0b001, 0b111]),
    ('M', [0b101, 0b111, 0b111, 0b101, 0b101]),
    ('N', [0b011, 0b101, 0b101, 0b101, 0b101]),
    ('O', [0b010, 0b101, 0b101, 0b101, 0b010]),
    ('P', [0b011, 0b101, 0b011, 0b001, 0b001]),
    ('Q', [0b010, 0b101, 0b101, 0b011, 0b110]),
    ('R', [0b011, 0b101, 0b011, 0b101, 0b101]),
    ('S', [0b110, 0b001, 0b010, 0b100, 0b011]),
    ('T', [0b111, 0b010, 0b010, 0b010, 0b010]),
    ('U', [0b101, 0b101, 0b101, 0b101, 0b111]),
    ('V', [0b101, 0b101, 0b101, 0b010, 0b010]),
    ('W', [0b101, 0b101, 0b111, 0b111, 0b101]),
    ('X', [0b101, 0b101, 0b010, 0b101, 0b101]),
    ('Y', [0b101, 0b101, 0b010, 0b010, 0b010]),
    ('Z', [0b111, 0b100, 0b010, 0b001, 0b111]),
    ('0', [0b010, 0b101, 0b101, 0b101, 0b010]),
    ('1', [0b010, 0b011, 0b010, 0b010, 0b111]),
    ('2', [0b011, 0b100, 0b010, 0b001, 0b111]),
    ('3', [0b011, 0b100, 0b010, 0b100, 0b011]),
    ('4', [0b101, 0b101, 0b111, 0b100, 0b100]),
    ('5', [0b111, 0b001, 0b011, 0b100, 0b011]),
    ('6', [0b110, 0b001, 0b011, 0b101, 0b010]),
    ('7', [0b111, 0b100, 0b010, 0b010, 0b010]),
    ('8', [0b010, 0b101, 0b010, 0b101, 0b010]),
    ('9', [0b010, 0b101, 0b110, 0b100, 0b011]),
    ('!', [0b010, 0b010, 0b010, 0b000, 0b010]),
    ('?', [0b011, 0b100, 0b010, 0b000, 0b010]),
    ('.', [0b000, 0b000, 0b000, 0b000, 0b010]),
    (',', [0b000, 0b000, 0b000, 0b010, 0b001]),
    (':', [0b000, 0b010, 0b000, 0b010, 0b000]),
    (';', [0b000, 0b010, 0b000, 0b010, 0b001]),
    ('-', [0b000, 0b000, 0b111, 0b000, 0b000]),
    ('+', [0b000, 0b010, 0b111, 0b010, 0b000]),
    ('\'', [0b010, 0b010, 0b000, 0b000, 0b000]),
    ('"', [0b101, 0b101, 0b000, 0b000, 0b000]),
    ('(', [0b100, 0b010, 0b010, 0b010, 0b100]),
    (')', [0b001, 0b010, 0b010, 0b010, 0b001]),
    ('[', [0b110, 0b010, 0b010, 0b010, 0b110]),
    (']', [0b011, 0b010, 0b010, 0b010, 0b011]),
    ('/', [0b100, 0b100, 0b010, 0b001, 0b001]),
    ('&', [0b010, 0b101, 0b010, 0b101, 0b110]),
    ('_', [0b000, 0b000, 0b000, 0b000, 0b111]),
    ('=', [0b000, 0b111, 0b000, 0b111, 0b000]),
    ('#', [0b101, 0b111, 0b101, 0b111, 0b101]),
    ('*', [0b101, 0b010, 0b101, 0b000, 0b000]),
    ('%', [0b101, 0b100, 0b010, 0b001, 0b101]),
    ('<', [0b100, 0b010, 0b001, 0b010, 0b100]),
    ('>', [0b001, 0b010, 0b100, 0b010, 0b001]),
    ('@', [0b010, 0b101, 0b111, 0b001, 0b110]),
    ('$', [0b110, 0b011, 0b010, 0b110, 0b011]),
];

const QUADRANTS: [char; 16] = [
    ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
];

/// (x, y, bit) of each dot in a Braille cell.
const BRAILLE: [(usize, usize, u32); 8] = [
    (0, 0, 0x01),
    (0, 1, 0x02),
    (0, 2, 0x04),
    (1, 0, 0x08),
    (1, 1, 0x10),
    (1, 2, 0x20),
    (0, 3, 0x40),
    (1, 3, 0x80),
];

impl BitmapFont {
    /// Parses `half`, `quadrant:bold`, … (the part after `bitmap:`). Default: `half`.
    pub fn from_spec(arg: &str) -> Result<Self> {
        let mut font = Self {
            mode: BlockMode::Half,
            bold: false,
            small: false,
            effects: Effects::default(),
        };
        for part in arg.split(':').filter(|p| !p.is_empty()) {
            match part {
                "full" => font.mode = BlockMode::Full,
                "half" => font.mode = BlockMode::Half,
                "quadrant" => font.mode = BlockMode::Quadrant,
                "braille" => font.mode = BlockMode::Braille,
                "bold" => font.bold = true,
                "small" => font.small = true,
                "hollow" => font.effects.hollow = true,
                _ if part.contains('=') => {
                    let (name, value) = part.split_once('=').unwrap_or_default();
                    match name {
                        "gradient" => font.effects.gradient = colours(name, value)?,
                        "rainbow" => font.effects.rainbow = colours(name, value)?,
                        "outline" => font.effects.outline = Some(colour(name, value)?),
                        "shadow" => font.effects.shadow = Some(colour(name, value)?),
                        _ => bail!("unknown bitmap effect '{name}' (expected gradient, rainbow, outline or shadow)"),
                    }
                }
                other => {
                    bail!(
                        "unknown bitmap option '{other}' (expected full, half, quadrant, braille, bold, small, \
                         hollow, gradient=, rainbow=, outline= or shadow=)"
                    )
                }
            }
        }
        Ok(font)
    }

    /// The pixel rows of `c`, bit 0 on the left.
    fn glyph(&self, c: char) -> Option<Vec<u8>> {
        if self.small {
            let c = c.to_ascii_uppercase();
            SMALL.iter().find(|(g, _)| *g == c).map(|(_, rows)| rows.to_vec())
        } else {
            BASIC_FONTS
                .get(c)
                .or_else(|| LATIN_FONTS.get(c))
                .map(|rows| rows.to_vec())
        }
    }

    /// The text as a pixel grid, `grid[y][x]`, without empty rows at the bottom.
    /// Columns per letter, spacing included.
    fn cell_width(&self) -> usize {
        // The small font has no spacing built in: one empty column between letters. Bold
        // glyphs are smeared one pixel to the right. Outlines go around each letter, so
        // they need two more columns, or the outlines of neighbours would run together.
        let glyph_width = if self.small { 3 } else { 8 };
        glyph_width + usize::from(self.small) + usize::from(self.bold) + 2 * usize::from(self.effects.outline.is_some())
    }

    fn pixels(&self, text: &str) -> Option<Vec<Vec<bool>>> {
        // Bold glyphs are smeared one pixel to the right, so they need an extra column.
        let (glyph_width, height) = if self.small { (3, 5) } else { (8, 8) };
        let cell = self.cell_width();
        let count = text.chars().count();
        let mut grid = vec![vec![false; count * cell]; height];
        for (i, c) in text.chars().enumerate() {
            let glyph = self.glyph(c)?;
            for (y, row) in glyph.iter().enumerate() {
                for x in 0..glyph_width {
                    if row & (1 << x) != 0 {
                        grid[y][i * cell + x] = true;
                        if self.bold {
                            grid[y][i * cell + x + 1] = true;
                        }
                    }
                }
            }
        }
        while grid.last().is_some_and(|row| row.iter().all(|p| !p)) {
            grid.pop();
        }
        Some(grid)
    }
}

/// Which empty pixels can be reached from the edge of the grid without crossing a letter:
/// everything but the holes inside letters.
fn outside(grid: &[Vec<Option<Ink>>], letter: impl Fn(usize, usize) -> bool) -> Vec<Vec<bool>> {
    let (w, h) = (grid[0].len(), grid.len());
    let solid = |x: usize, y: usize| grid[y][x].is_some() || letter(x, y);
    let mut seen = vec![vec![false; w]; h];
    let mut todo: Vec<(usize, usize)> = (0..w)
        .flat_map(|x| [(x, 0), (x, h - 1)])
        .chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]))
        .collect();
    while let Some((x, y)) = todo.pop() {
        if seen[y][x] || solid(x, y) {
            continue;
        }
        seen[y][x] = true;
        if x > 0 {
            todo.push((x - 1, y));
        }
        if y > 0 {
            todo.push((x, y - 1));
        }
        if x + 1 < w {
            todo.push((x + 1, y));
        }
        if y + 1 < h {
            todo.push((x, y + 1));
        }
    }
    seen
}

impl BitmapFont {
    /// The pixels with their colours, effects applied.
    fn inked(&self, text: &str) -> Option<Vec<Vec<Option<Ink>>>> {
        let grid = self.pixels(text)?;
        if grid.is_empty() {
            return None;
        }
        let fx = &self.effects;
        let cell = self.cell_width();
        let height = grid.len();
        let per_cell = match self.mode {
            BlockMode::Full => 1,
            BlockMode::Half | BlockMode::Quadrant => 2,
            BlockMode::Braille => 4,
        };
        // Room around the letters for the outline and the shadow.
        let pad = usize::from(fx.outline.is_some());
        let extra = pad + usize::from(fx.shadow.is_some());
        let (w, h) = (grid[0].len() + pad + extra, height + pad + extra);
        let glyph = |x: usize, y: usize| {
            x.checked_sub(pad)
                .zip(y.checked_sub(pad))
                .is_some_and(|(gx, gy)| gy < height && gx < grid[0].len() && grid[gy][gx])
        };
        let mut out = vec![vec![None; w]; h];
        for (y, row) in out.iter_mut().enumerate() {
            for (x, px) in row.iter_mut().enumerate() {
                if !glyph(x, y) || fx.hollow {
                    continue;
                }
                // The gradient steps once per text row, so a cell never needs two colours.
                let rows = h.div_ceil(per_cell);
                let ink = if !fx.gradient.is_empty() {
                    Some(fx.gradient[(y / per_cell) * fx.gradient.len() / rows])
                } else if !fx.rainbow.is_empty() {
                    Some(fx.rainbow[((x - pad) / cell) % fx.rainbow.len()])
                } else {
                    None
                };
                *px = Some(ink);
            }
        }
        if let Some(line) = fx.outline {
            for (y, row) in out.iter_mut().enumerate() {
                for (x, px) in row.iter_mut().enumerate() {
                    let near = (-1..=1_isize).any(|dy| {
                        (-1..=1_isize).any(|dx| match (x.checked_add_signed(dx), y.checked_add_signed(dy)) {
                            (Some(nx), Some(ny)) => glyph(nx, ny),
                            _ => false,
                        })
                    });
                    if near && !glyph(x, y) {
                        *px = Some(Some(line));
                    }
                }
            }
        }
        if let Some(shade) = fx.shadow {
            // Only outside the letters: holes like the two in B stay open (a shadow in them
            // makes B look like D), and hollow letters stay empty.
            let outside = outside(&out, glyph);
            for y in (1..h).rev() {
                for x in (1..w).rev() {
                    let cast = out[y - 1][x - 1].is_some() && out[y - 1][x - 1] != Some(Some(shade));
                    if out[y][x].is_none() && outside[y][x] && cast {
                        out[y][x] = Some(Some(shade));
                    }
                }
            }
        }
        Some(out)
    }

    /// Renders with colours: each half-block cell can show two colours (top as foreground,
    /// bottom as background).
    fn render_inked(&self, text: &str) -> Option<Art> {
        let grid = self.inked(text)?;
        let (w, h) = (grid[0].len(), grid.len());
        let px = |x: usize, y: usize| if x < w && y < h { grid[y][x] } else { None };
        let first = |pixels: &[Option<Ink>]| pixels.iter().flatten().next().copied();
        let cell = |ch: char, fg: Ink, bg: Ink| ArtCell { ch, fg, bg };
        let rows: Vec<Vec<ArtCell>> = match self.mode {
            BlockMode::Full => (0..h)
                .map(|y| {
                    (0..w)
                        .flat_map(|x| match px(x, y) {
                            Some(ink) => [cell('█', ink, None); 2],
                            None => [ArtCell::plain(' '); 2],
                        })
                        .collect()
                })
                .collect(),
            BlockMode::Half => (0..h)
                .step_by(2)
                .map(|y| {
                    (0..w)
                        .map(|x| match (px(x, y), px(x, y + 1)) {
                            (None, None) => ArtCell::plain(' '),
                            (Some(top), None) => cell('▀', top, None),
                            (None, Some(bottom)) => cell('▄', bottom, None),
                            // Two colours in one cell would need a background colour, and the
                            // letter shape would get lost without colours: the top one wins.
                            (Some(top), Some(_)) => cell('█', top, None),
                        })
                        .collect()
                })
                .collect(),
            // One colour per cell: the first pixel's.
            BlockMode::Quadrant | BlockMode::Braille => {
                let plain = self.render_mask(&grid)?;
                let (cw, ch) = if self.mode == BlockMode::Quadrant {
                    (2, 2)
                } else {
                    (2, 4)
                };
                plain
                    .lines
                    .iter()
                    .enumerate()
                    .map(|(row, cells)| {
                        cells
                            .iter()
                            .enumerate()
                            .map(|(col, c)| {
                                let pixels: Vec<Option<Ink>> = (0..ch)
                                    .flat_map(|dy| (0..cw).map(move |dx| (col * cw + dx, row * ch + dy)))
                                    .map(|(x, y)| px(x, y))
                                    .collect();
                                ArtCell {
                                    fg: first(&pixels).flatten(),
                                    ..*c
                                }
                            })
                            .collect()
                    })
                    .collect()
            }
        };
        Some(Art::from_cells(rows))
    }

    /// The shape alone, from a grid of set pixels.
    fn render_mask(&self, grid: &[Vec<Option<Ink>>]) -> Option<Art> {
        let mask: Vec<Vec<bool>> = grid
            .iter()
            .map(|row| row.iter().map(Option::is_some).collect())
            .collect();
        self.render_shape(&mask)
    }
}

impl BigFont for BitmapFont {
    fn render(&self, text: &str) -> Option<Art> {
        if self.effects.any() {
            return self.render_inked(text);
        }
        let grid = self.pixels(text)?;
        self.render_shape(&grid)
    }
}

impl BitmapFont {
    fn render_shape(&self, grid: &[Vec<bool>]) -> Option<Art> {
        if grid.is_empty() {
            return None;
        }
        let (w, h) = (grid[0].len(), grid.len());
        let p = |x: usize, y: usize| x < w && y < h && grid[y][x];
        let bit = |x: usize, y: usize, shift: usize| usize::from(p(x, y)) << shift;

        let lines: Vec<String> = match self.mode {
            BlockMode::Full => (0..h)
                .map(|y| (0..w).map(|x| if p(x, y) { "██" } else { "  " }).collect())
                .collect(),
            BlockMode::Half => (0..h)
                .step_by(2)
                .map(|y| {
                    (0..w)
                        .map(|x| match (p(x, y), p(x, y + 1)) {
                            (true, true) => '█',
                            (true, false) => '▀',
                            (false, true) => '▄',
                            (false, false) => ' ',
                        })
                        .collect()
                })
                .collect(),
            BlockMode::Quadrant => (0..h)
                .step_by(2)
                .map(|y| {
                    (0..w)
                        .step_by(2)
                        .map(|x| QUADRANTS[bit(x, y, 0) | bit(x + 1, y, 1) | bit(x, y + 1, 2) | bit(x + 1, y + 1, 3)])
                        .collect()
                })
                .collect(),
            BlockMode::Braille => (0..h)
                .step_by(4)
                .map(|y| {
                    (0..w)
                        .step_by(2)
                        .map(|x| {
                            let dots: u32 = BRAILLE
                                .iter()
                                .filter(|(dx, dy, _)| p(x + dx, y + dy))
                                .map(|(_, _, bit)| bit)
                                .sum();
                            if dots == 0 {
                                ' '
                            } else {
                                char::from_u32(0x2800 + dots).unwrap_or(' ')
                            }
                        })
                        .collect()
                })
                .collect(),
        };
        Some(Art::from_strings(lines))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(spec: &str, text: &str) -> Art {
        BitmapFont::from_spec(spec).unwrap().render(text).unwrap()
    }

    #[test]
    fn heights_per_mode() {
        // Capital letters use 7 of the 8 pixel rows.
        assert_eq!(render("full", "THEMD").lines.len(), 7);
        assert_eq!(render("half", "THEMD").lines.len(), 4);
        assert_eq!(render("quadrant", "THEMD").lines.len(), 4);
        assert_eq!(render("braille", "THEMD").lines.len(), 2);
    }

    #[test]
    fn widths_per_mode() {
        // font8x8's "H" is 6 pixels wide; bold adds one pixel and a 9-pixel cell.
        assert_eq!(render("half", "H").width(), 6);
        assert_eq!(render("half:bold", "HH").width(), 9 + 7);
        assert_eq!(render("full", "H").width(), 12);
    }

    #[test]
    fn colour_effects() {
        let fg = |art: &Art| -> Vec<Vec<Option<u8>>> {
            art.lines
                .iter()
                .map(|l| l.iter().filter(|c| c.ch != ' ').map(|c| c.fg).collect())
                .collect()
        };
        // Gradient: one colour per text row, never a background colour.
        let art = render("half:small:gradient=ec", "I");
        assert_eq!(art.text(), ["▀█▀", " █", "▀▀▀"]);
        assert_eq!(fg(&art), [vec![Some(14); 3], vec![Some(14)], vec![Some(12); 3]]);
        assert!(art.lines.iter().flatten().all(|c| c.bg.is_none()));
        // Rainbow: one colour per letter.
        let art = render("half:small:rainbow=12", "II");
        assert_eq!(
            art.lines[0]
                .iter()
                .filter(|c| c.ch != ' ')
                .filter_map(|c| c.fg)
                .collect::<Vec<_>>(),
            [1, 1, 1, 2, 2, 2]
        );
        // Outline and shadow add a column (and a row), hollow keeps the inside empty.
        let plain = render("half:small", "I");
        let outlined = render("half:small:outline=a:hollow", "I");
        assert_eq!(outlined.width(), plain.width() + 2);
        assert!(outlined.lines.iter().flatten().all(|c| c.ch == ' ' || c.fg == Some(10)));
        let shaded = render("half:small:shadow=8:hollow:outline=a", "I");
        assert_eq!(shaded.width(), outlined.width() + 1);
        // Without effects the heading colour is used: no palette colours at all.
        assert!(plain.lines.iter().flatten().all(|c| c.fg.is_none()));
        // Shadows stay out of the holes in letters, or B looks like D.
        let shaded = render("full:shadow=8", "B");
        let hole = |art: &Art| art.lines[2].iter().skip(4).take(4).map(|c| c.ch).collect::<String>();
        assert_eq!(hole(&shaded), hole(&render("full", "B")));
        // Outlined letters keep a gap between them.
        let two = render("half:small:outline=a", "II");
        assert!(two.lines.iter().any(|l| l.get(5).is_some_and(|c| c.ch == ' ')));
        assert!(BitmapFont::from_spec("half:gradient=xy").is_err());
        assert!(BitmapFont::from_spec("half:outline=ab").is_err());
        assert!(BitmapFont::from_spec("half:glow=1").is_err());
    }

    #[test]
    fn small_font_fits_three_rows() {
        let art = render("half:small", "Transforming 2026!");
        assert_eq!(art.lines.len(), 3);
        assert_eq!(render("quadrant:small", "AB").lines.len(), 3);
        assert_eq!(
            render("half:small", "ab").text(),
            render("half:small", "AB").text(),
            "small capitals"
        );
        assert_eq!(render("half:small", "H").text(), ["█ █", "█▀█", "▀ ▀"]);
        assert!(
            BitmapFont::from_spec("half:small").unwrap().render("ä").is_none(),
            "folded before"
        );
        for (c, _) in SMALL {
            assert!(
                BitmapFont::from_spec("half:small")
                    .unwrap()
                    .render(&format!("{c}A"))
                    .is_some()
            );
        }
    }

    #[test]
    fn umlauts_and_missing_glyphs() {
        assert!(BitmapFont::from_spec("half").unwrap().render("Größe").is_some());
        assert!(BitmapFont::from_spec("half").unwrap().render("日本").is_none());
        assert!(BitmapFont::from_spec("half").unwrap().render("   ").is_none());
    }
}
