//! `TheDraw` fonts (`.TDF`), the big-letter fonts of BBS logos.
//!
//! File layout (all numbers little-endian):
//!
//! ```text
//! 0      20 bytes   "\x13TheDraw FONTS file\x1a"
//! then for each font:
//! +0      4 bytes   55 AA 00 FF
//! +4      1 byte    name length (at most 12)
//! +5     12 bytes   name
//! +17     4 bytes   unused
//! +21     1 byte    type: 0 outline, 1 block, 2 colour
//! +22     1 byte    letter spacing
//! +23     2 bytes   size of the character data
//! +25   188 bytes   94 offsets into the character data for '!'..'~', FFFF = missing
//! +213              character data; the next font starts right after it
//! ```
//!
//! A character is: width, height, then cells row by row. 0x0D ends a row, 0x00 ends the
//! character. Colour fonts store (character, attribute) pairs: foreground in the low
//! nibble, background in bits 4–6.
//!
//! Not documented anywhere reliable, so these are themd's own choices: `&` (a descender
//! marker in `TheDraw`; real fonts use it black on black) is drawn as a transparent cell;
//! a space is half as wide as the font's average letter; a letter missing from a font is
//! drawn in the other case if the font has that; outline fonts use one fixed outline style.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::files::Files;

use super::{Art, ArtCell, BigFont, cp437};

const SIGNATURE: &[u8] = b"\x13TheDraw FONTS file\x1a";
const FONT_MAGIC: [u8; 4] = [0x55, 0xAA, 0x00, 0xFF];
const HEADER_SIZE: usize = 213;
const FIRST_CHAR: u8 = b'!';
const CHAR_COUNT: usize = 94;

/// A sample colour font that ships inside themd, generated from the bitmap font
/// (see `generate_builtin_font` in the tests).
const BUILTIN: &[u8] = include_bytes!("../../fonts/themd.tdf");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TdfKind {
    Outline,
    Block,
    Color,
}

impl TdfKind {
    pub fn name(self) -> &'static str {
        match self {
            TdfKind::Outline => "outline",
            TdfKind::Block => "block",
            TdfKind::Color => "colour",
        }
    }
}

#[derive(Clone, Debug)]
struct Glyph {
    width: usize,
    rows: Vec<Vec<ArtCell>>,
}

#[derive(Clone, Debug)]
pub struct TdfFont {
    pub name: String,
    pub kind: TdfKind,
    spacing: usize,
    space_width: usize,
    glyphs: Vec<Option<Glyph>>,
}

impl TdfFont {
    /// Loads one font from a spec: `path.tdf`, `path.tdf#2`, `path.tdf#Name` or `builtin`.
    /// Loads one font from a file: the first, or the one `selector` names by index or name.
    pub fn load(file: &str, selector: Option<&str>, base_dir: Option<&Path>, files: &dyn Files) -> Result<Self> {
        let fonts = read_fonts(file, base_dir, files)?;
        let font = match selector {
            None => fonts.into_iter().next(),
            Some(sel) => match sel.parse::<usize>() {
                Ok(index) => fonts.into_iter().nth(index),
                Err(_) => fonts.into_iter().find(|f| f.name.eq_ignore_ascii_case(sel)),
            },
        };
        font.with_context(|| {
            format!(
                "no font '{}' in {file} (see themd --fonts {file})",
                selector.unwrap_or("0")
            )
        })
    }

    fn glyph(&self, c: char) -> Option<&Glyph> {
        let lookup = |c: char| {
            let index = u32::from(c).checked_sub(u32::from(FIRST_CHAR))?;
            self.glyphs.get(usize::try_from(index).ok()?)?.as_ref()
        };
        // Many fonts only have capitals, some only lowercase letters.
        lookup(c)
            .or_else(|| lookup(c.to_ascii_uppercase()))
            .or_else(|| lookup(c.to_ascii_lowercase()))
    }

    /// How many characters from `'!'..='~'` the font has.
    pub fn glyph_count(&self) -> usize {
        self.glyphs.iter().flatten().count()
    }
}

impl BigFont for TdfFont {
    fn render(&self, text: &str) -> Option<Art> {
        let glyphs: Vec<Option<&Glyph>> = text
            .chars()
            .map(|c| if c == ' ' { Some(None) } else { self.glyph(c).map(Some) })
            .collect::<Option<_>>()?;
        if glyphs.iter().all(Option::is_none) {
            return None;
        }
        let height = glyphs.iter().flatten().map(|g| g.rows.len()).max().unwrap_or(0);
        let mut lines = vec![Vec::new(); height];
        for (i, glyph) in glyphs.iter().enumerate() {
            for line in &mut lines {
                if i > 0 {
                    line.extend(std::iter::repeat_n(ArtCell::BLANK, self.spacing));
                }
                let start = line.len();
                match glyph {
                    None => line.extend(std::iter::repeat_n(ArtCell::BLANK, self.space_width)),
                    Some(g) => line.resize(start + g.width, ArtCell::BLANK),
                }
            }
            if let Some(g) = glyph {
                for (y, row) in g.rows.iter().enumerate() {
                    let line = &mut lines[y];
                    let start = line.len() - g.width;
                    for (x, cell) in row.iter().enumerate().take(g.width) {
                        line[start + x] = *cell;
                    }
                }
            }
        }
        Some(Art::from_cells(lines))
    }
}

/// All fonts in a TDF file (or the built-in sample for `builtin`).
pub fn read_fonts(file: &str, base_dir: Option<&Path>, files: &dyn Files) -> Result<Vec<TdfFont>> {
    if file == "builtin" {
        return parse(BUILTIN).context("built-in TDF font");
    }
    let mut path = PathBuf::from(file);
    if path.is_relative() {
        if let Some(dir) = base_dir {
            path = dir.join(path);
        }
    }
    let bytes = files
        .read(&path)
        .with_context(|| format!("cannot read TDF font {}", path.display()))?;
    parse(&bytes).with_context(|| format!("cannot load TDF font {}", path.display()))
}

pub fn parse(bytes: &[u8]) -> Result<Vec<TdfFont>> {
    if !bytes.starts_with(SIGNATURE) {
        bail!("not a TheDraw font file (signature missing)");
    }
    let mut fonts = Vec::new();
    let mut pos = SIGNATURE.len();
    while pos + HEADER_SIZE <= bytes.len() && bytes[pos..pos + 4] == FONT_MAGIC {
        let header = &bytes[pos..pos + HEADER_SIZE];
        let name_len = usize::from(header[4]).min(12);
        let name: String = header[5..5 + name_len]
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| cp437::to_char(b))
            .collect::<String>()
            .trim()
            .to_string();
        let kind = match header[21] {
            0 => TdfKind::Outline,
            1 => TdfKind::Block,
            2 => TdfKind::Color,
            other => bail!("font {} ('{name}') has unknown type {other}", fonts.len()),
        };
        let spacing = usize::from(header[22]).min(40);
        let data_size = usize::from(u16::from_le_bytes([header[23], header[24]]));
        let data_start = pos + HEADER_SIZE;
        let data = &bytes[data_start..(data_start + data_size).min(bytes.len())];

        let glyphs: Vec<Option<Glyph>> = (0..CHAR_COUNT)
            .map(|i| {
                let offset = u16::from_le_bytes([header[25 + 2 * i], header[26 + 2 * i]]);
                // A broken character is treated as missing rather than failing the font.
                (offset != 0xFFFF)
                    .then(|| parse_glyph(data, usize::from(offset), kind))
                    .flatten()
            })
            .collect();

        let widths: Vec<usize> = glyphs.iter().flatten().map(|g| g.width).collect();
        let average = widths.iter().sum::<usize>() / widths.len().max(1);
        fonts.push(TdfFont {
            name,
            kind,
            spacing,
            space_width: (average / 2).max(1),
            glyphs,
        });
        pos = data_start + data_size;
    }
    if fonts.is_empty() {
        bail!("the file contains no fonts");
    }
    Ok(fonts)
}

fn parse_glyph(data: &[u8], offset: usize, kind: TdfKind) -> Option<Glyph> {
    let width = usize::from(*data.get(offset)?);
    let mut pos = offset + 2; // skip width and height; the height byte is unreliable
    let mut rows: Vec<Vec<ArtCell>> = vec![Vec::new()];
    loop {
        let byte = *data.get(pos)?;
        pos += 1;
        match byte {
            0x00 => break,
            0x0D => rows.push(Vec::new()),
            _ => {
                let cell = match kind {
                    TdfKind::Color => {
                        let attribute = *data.get(pos)?;
                        pos += 1;
                        color_cell(byte, attribute)
                    }
                    TdfKind::Block => plain_cell(byte),
                    TdfKind::Outline => ArtCell::plain(outline_char(byte)),
                };
                rows.last_mut()?.push(cell);
            }
        }
    }
    while rows.last().is_some_and(Vec::is_empty) {
        rows.pop();
    }
    let width = rows.iter().map(Vec::len).max().unwrap_or(0).max(width);
    (width > 0).then_some(Glyph { width, rows })
}

fn plain_cell(byte: u8) -> ArtCell {
    if byte == b'&' {
        ArtCell::BLANK
    } else {
        ArtCell::plain(cp437::to_char(byte))
    }
}

fn color_cell(byte: u8, attribute: u8) -> ArtCell {
    if byte == b'&' {
        return ArtCell::BLANK;
    }
    let background = (attribute >> 4) & 0x07;
    ArtCell {
        ch: cp437::to_char(byte),
        fg: Some(attribute & 0x0F),
        // Black is the screen colour in TheDraw, so it becomes the terminal's background.
        bg: (background != 0).then_some(background),
    }
}

/// Outline fonts store letters that stand for line pieces. This is the one style themd
/// draws them in (double lines outside, single lines inside).
fn outline_char(byte: u8) -> char {
    let code = match byte {
        b'A' => 0xCD,
        b'B' => 0xC4,
        b'C' => 0xB3,
        b'D' => 0xBA,
        b'E' => 0xD5,
        b'F' => 0xBB,
        b'G' => 0xD6,
        b'H' => 0xBF,
        b'I' => 0xC8,
        b'J' => 0xBE,
        b'K' => 0xC0,
        b'L' => 0xBD,
        b'M' => 0xB5,
        b'N' => 0xC7,
        // Hard spaces, the leading-space filler, the descender marker, and letters
        // whose meaning isn't documented.
        b'O' | b'@' | b'&' | 0xF7 | b'P'..=b'Z' => b' ',
        other => other,
    };
    cp437::to_char(code)
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation)] // test fonts are a few bytes long
pub(crate) mod tests {
    use super::*;
    use crate::font::{BigFont, BitmapFont};

    /// One glyph for the encoder: rows of (CP437 byte, attribute).
    pub type Cells = Vec<Vec<(u8, u8)>>;

    /// One font for the encoder: (name, type byte, spacing, glyphs).
    pub type FontDef<'a> = (&'a str, u8, u8, Vec<(char, Cells)>);

    /// Writes a TDF file.
    pub fn encode(fonts: &[FontDef]) -> Vec<u8> {
        let mut out = SIGNATURE.to_vec();
        for (name, kind, spacing, glyphs) in fonts {
            let mut offsets = [0xFFFFu16; CHAR_COUNT];
            let mut data = Vec::new();
            for (c, rows) in glyphs {
                offsets[(*c as u8 - FIRST_CHAR) as usize] = data.len() as u16;
                data.push(rows.iter().map(Vec::len).max().unwrap_or(0) as u8);
                data.push(rows.len() as u8);
                for (y, row) in rows.iter().enumerate() {
                    if y > 0 {
                        data.push(0x0D);
                    }
                    for &(ch, attribute) in row {
                        data.push(ch);
                        if *kind == 2 {
                            data.push(attribute);
                        }
                    }
                }
                data.push(0);
            }
            out.extend(FONT_MAGIC);
            out.push(name.len() as u8);
            let mut name_field = [0u8; 12];
            name_field[..name.len()].copy_from_slice(name.as_bytes());
            out.extend(name_field);
            out.extend([0; 4]);
            out.push(*kind);
            out.push(*spacing);
            out.extend((data.len() as u16).to_le_bytes());
            for offset in offsets {
                out.extend(offset.to_le_bytes());
            }
            out.extend(data);
        }
        out
    }

    fn cells(rows: &[&str], attribute: u8) -> Cells {
        rows.iter()
            .map(|r| r.bytes().map(|b| (b, attribute)).collect())
            .collect()
    }

    #[test]
    fn block_font_with_spacing_and_space() {
        let file = encode(&[(
            "Tiny",
            1,
            1,
            vec![('A', cells(&["/\\", "||"], 0)), ('B', cells(&["|)", "|)"], 0))],
        )]);
        let fonts = parse(&file).unwrap();
        assert_eq!(fonts[0].name, "Tiny");
        assert_eq!(fonts[0].kind, TdfKind::Block);
        assert_eq!(fonts[0].glyph_count(), 2);
        // Lowercase falls back to capitals; space is half the average width (1 column).
        let art = fonts[0].render("ab a").unwrap();
        assert_eq!(art.text(), ["/\\ |)   /\\", "|| |)   ||"]);
        assert!(fonts[0].render("A?").is_none());
    }

    #[test]
    fn capitals_fall_back_to_lowercase() {
        let file = encode(&[("Lower", 1, 0, vec![('a', cells(&["a"], 0))])]);
        let font = &parse(&file).unwrap()[0];
        assert_eq!(font.render("A").unwrap().text(), ["a"]);
    }

    #[test]
    fn color_font_cells_and_several_fonts() {
        // White on blue, and light red on black (black background becomes "none").
        let glyph = vec![vec![(0xDB, 0x1F), (0xDF, 0x0C)], vec![(b'&', 0x00)]];
        let file = encode(&[
            ("First", 1, 0, vec![('X', cells(&["X"], 0))]),
            ("Second", 2, 0, vec![('X', glyph)]),
        ]);
        let fonts = parse(&file).unwrap();
        assert_eq!(fonts.len(), 2);
        assert_eq!(fonts[1].kind, TdfKind::Color);
        let art = fonts[1].render("X").unwrap();
        assert_eq!(art.lines.len(), 1, "the transparent second row is trimmed");
        assert_eq!(
            art.lines[0][0],
            ArtCell {
                ch: '█',
                fg: Some(15),
                bg: Some(1)
            }
        );
        assert_eq!(
            art.lines[0][1],
            ArtCell {
                ch: '▀',
                fg: Some(12),
                bg: None
            }
        );
    }

    #[test]
    fn load_picks_font_by_index_or_name() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_path_buf();
        let file = encode(&[
            ("One", 1, 0, vec![('A', cells(&["1"], 0))]),
            ("Two", 1, 0, vec![('A', cells(&["2"], 0))]),
        ]);
        std::fs::write(dir.join("f.tdf"), file).unwrap();
        let text = |selector| {
            TdfFont::load("f.tdf", selector, Some(&dir), &crate::files::Disk)
                .unwrap()
                .render("A")
                .unwrap()
                .text()
        };
        assert_eq!(text(None), ["1"]);
        assert_eq!(text(Some("1")), ["2"]);
        assert_eq!(text(Some("two")), ["2"]);
        assert!(TdfFont::load("f.tdf", Some("Three"), Some(&dir), &crate::files::Disk).is_err());
    }

    #[test]
    fn rejects_other_files() {
        assert!(parse(b"hello").is_err());
        assert!(parse(SIGNATURE).is_err());
    }

    #[test]
    fn truncated_character_is_missing_not_fatal() {
        let mut file = encode(&[("Cut", 1, 0, vec![('A', cells(&["ab"], 0)), ('B', cells(&["cd"], 0))])]);
        file.truncate(file.len() - 2); // cut into the last character
        let fonts = parse(&file).unwrap();
        assert!(fonts[0].render("A").is_some());
        assert!(fonts[0].render("B").is_none());
    }

    #[test]
    fn builtin_font_loads() {
        let font = TdfFont::load("builtin", None, None, &crate::files::Disk).unwrap();
        assert_eq!(font.kind, TdfKind::Color);
        assert_eq!(font.glyph_count(), CHAR_COUNT);
        let art = font.render("Hello").unwrap();
        assert_eq!(art.lines.len(), 4);
        assert!(art.lines.iter().flatten().any(|c| c.fg.is_some()));
    }

    /// Writes `fonts/themd.tdf`: the bitmap font in half blocks, as a colour TDF font with
    /// a light-to-dark gradient. Run with `cargo test generate_builtin_font -- --ignored`.
    #[test]
    #[ignore = "writes fonts/builtin.tdf; run by hand after changing the bitmap font"]
    fn generate_builtin_font() {
        let bitmap = BitmapFont::from_spec("half:bold").unwrap();
        let gradient = [0x0F, 0x0B, 0x03, 0x09]; // white, light cyan, cyan, light blue
        let glyphs: Vec<(char, Cells)> = (FIRST_CHAR..FIRST_CHAR + CHAR_COUNT as u8)
            .map(char::from)
            .map(|c| {
                let art = bitmap
                    .render(&c.to_string())
                    .unwrap_or_else(|| Art::from_strings(["?"]));
                let rows = art
                    .lines
                    .iter()
                    .enumerate()
                    .map(|(y, line)| {
                        line.iter()
                            .map(|cell| (cp437::from_char(cell.ch).unwrap(), gradient[y.min(3)]))
                            .collect()
                    })
                    .collect();
                (c, rows)
            })
            .collect();
        let file = encode(&[("themd", 2, 1, glyphs)]);
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts/themd.tdf");
        std::fs::write(&path, file).unwrap();
        println!("wrote {}", path.display());
    }
}
