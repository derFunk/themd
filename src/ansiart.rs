//! Reads ANSI and ASCII art files (`.ans`, `.asc`, `.diz`, `.nfo`) into a grid of cells.
//!
//! Handles CP437 bytes (or UTF-8 text), the ANSI escape codes that art editors write
//! (colours, cursor moves) and the SAUCE record at the end of a file.

use crate::font::{ArtCell, cp437};

/// The art as rows of cells, all padded to the same width.
pub fn parse(bytes: &[u8]) -> Vec<Vec<ArtCell>> {
    let (data, sauce_width) = strip_sauce(bytes);
    // Ctrl-Z marks the end of the file in DOS art.
    let data = data.iter().position(|&b| b == 0x1A).map_or(data, |end| &data[..end]);

    let has_escapes = data.contains(&0x1B);
    // Art from an editor wraps at its canvas width (80 unless SAUCE says otherwise).
    let wrap = sauce_width.or(has_escapes.then_some(80)).unwrap_or(usize::MAX);
    let chars: Vec<char> = match std::str::from_utf8(data) {
        Ok(text) if data.iter().any(|&b| b >= 0x80) => text.chars().collect(),
        _ => data
            .iter()
            .map(|&b| {
                if is_control(b) {
                    char::from(b)
                } else {
                    cp437::to_char(b)
                }
            })
            .collect(),
    };

    let mut grid = Grid {
        rows: Vec::new(),
        x: 0,
        y: 0,
        wrap,
        pen: Pen::default(),
        saved: (0, 0),
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        match c {
            '\u{1b}' if chars.get(i) == Some(&'[') => {
                // CSI: parameters, then one final letter.
                let start = i + 1;
                let mut end = start;
                while end < chars.len() && !chars[end].is_ascii_alphabetic() {
                    end += 1;
                }
                let Some(&command) = chars.get(end) else { break };
                let params: String = chars[start..end].iter().collect();
                grid.csi(&params, command);
                i = end + 1;
            }
            '\u{1b}' => {}
            '\r' => grid.x = 0,
            '\n' => {
                grid.x = 0;
                grid.y += 1;
            }
            '\t' => grid.x = (grid.x / 8 + 1) * 8,
            c => grid.put(c),
        }
    }

    let mut rows = grid.rows;
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    for row in &mut rows {
        row.resize(width, ArtCell::BLANK);
    }
    while rows.last().is_some_and(|r| r.iter().all(|c| *c == ArtCell::BLANK)) {
        rows.pop();
    }
    rows
}

/// Bytes that are commands rather than CP437 pictures.
fn is_control(b: u8) -> bool {
    matches!(b, 0x1B | b'\r' | b'\n' | b'\t')
}

/// Removes the SAUCE record (and its comment block); returns the art and the canvas width.
fn strip_sauce(bytes: &[u8]) -> (&[u8], Option<usize>) {
    let Some(start) = bytes.len().checked_sub(128) else {
        return (bytes, None);
    };
    let record = &bytes[start..];
    if !record.starts_with(b"SAUCE00") {
        return (bytes, None);
    }
    let data_type = record[94];
    let t_info1 = usize::from(u16::from_le_bytes([record[96], record[97]]));
    let width = (data_type == 1 && t_info1 > 0).then_some(t_info1);
    let comments = usize::from(record[104]);
    let end = start.saturating_sub(if comments > 0 { 5 + 64 * comments } else { 0 });
    (&bytes[..end], width)
}

#[derive(Clone, Copy, Default)]
struct Pen {
    fg: Option<u8>,
    bg: Option<u8>,
    bold: bool,
    blink: bool,
}

impl Pen {
    fn cell(self, ch: char) -> ArtCell {
        let fg = if self.bold {
            Some(self.fg.unwrap_or(7) | 8)
        } else {
            self.fg
        };
        // Blink means bright background in iCE colour art, which is what art editors save.
        let bg = if self.blink {
            Some(self.bg.unwrap_or(0) | 8)
        } else {
            self.bg
        };
        ArtCell {
            ch,
            fg,
            bg: bg.filter(|&b| b != 0),
        }
    }

    fn sgr(&mut self, params: &str) {
        let codes: Vec<u16> = params.split(';').map(|p| p.parse().unwrap_or(0)).collect();
        let mut i = 0;
        while i < codes.len() {
            match codes[i] {
                0 => *self = Pen::default(),
                1 => self.bold = true,
                5 | 6 => self.blink = true,
                22 => self.bold = false,
                25 => self.blink = false,
                n @ 30..=37 => self.fg = u8::try_from(n - 30).ok(),
                39 => self.fg = None,
                n @ 40..=47 => self.bg = u8::try_from(n - 40).ok(),
                49 => self.bg = None,
                n @ 90..=97 => self.fg = u8::try_from(n - 90).ok().map(|c| c | 8),
                n @ 100..=107 => self.bg = u8::try_from(n - 100).ok().map(|c| c | 8),
                // 256-colour and true-colour codes: skip their arguments.
                38 | 48 => i += if codes.get(i + 1) == Some(&5) { 2 } else { 4 },
                _ => {}
            }
            i += 1;
        }
    }
}

struct Grid {
    rows: Vec<Vec<ArtCell>>,
    x: usize,
    y: usize,
    wrap: usize,
    pen: Pen,
    saved: (usize, usize),
}

impl Grid {
    fn put(&mut self, ch: char) {
        if self.rows.len() <= self.y {
            self.rows.resize(self.y + 1, Vec::new());
        }
        let row = &mut self.rows[self.y];
        if row.len() <= self.x {
            row.resize(self.x + 1, ArtCell::BLANK);
        }
        row[self.x] = self.pen.cell(ch);
        self.x += 1;
        if self.x >= self.wrap {
            self.x = 0;
            self.y += 1;
        }
    }

    fn csi(&mut self, params: &str, command: char) {
        let n = || {
            params
                .trim_start_matches('?')
                .split(';')
                .next()
                .and_then(|p| p.parse().ok())
                .unwrap_or(1usize)
        };
        match command {
            'm' => self.pen.sgr(params),
            'C' => self.x += n(),
            'D' => self.x = self.x.saturating_sub(n()),
            'A' => self.y = self.y.saturating_sub(n()),
            'B' => self.y += n(),
            'H' | 'f' => {
                let mut parts = params.split(';').map(|p| p.parse::<usize>().unwrap_or(1).max(1));
                self.y = parts.next().unwrap_or(1) - 1;
                self.x = parts.next().unwrap_or(1) - 1;
            }
            's' => self.saved = (self.x, self.y),
            'u' => (self.x, self.y) = self.saved,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(rows: &[Vec<ArtCell>]) -> Vec<String> {
        rows.iter()
            .map(|r| r.iter().map(|c| c.ch).collect::<String>().trim_end().to_string())
            .collect()
    }

    #[test]
    fn cp437_colours_and_cursor() {
        // Bold red "█", reset, cursor forward 2, then a CP437 shade on a blue background.
        let bytes = b"\x1b[1;31m\xdb\x1b[0m\x1b[2C\x1b[44m\xb0\r\nab";
        let rows = parse(bytes);
        assert_eq!(text(&rows), ["█  ░", "ab"]);
        assert_eq!(
            rows[0][0],
            ArtCell {
                ch: '█',
                fg: Some(9),
                bg: None
            }
        );
        assert_eq!(rows[0][3].bg, Some(4));
        assert_eq!(rows[1][0].fg, None);
    }

    #[test]
    fn sauce_width_wraps_and_is_removed() {
        let mut bytes = b"abcdef".to_vec();
        bytes.push(0x1A);
        let mut sauce = vec![b' '; 128];
        sauce[..7].copy_from_slice(b"SAUCE00");
        sauce[94] = 1;
        sauce[96] = 3;
        sauce[97] = 0;
        sauce[104] = 0;
        bytes.extend(sauce);
        assert_eq!(text(&parse(&bytes)), ["abc", "def"]);
    }

    #[test]
    fn utf8_text_stays_utf8() {
        assert_eq!(text(&parse("╔═╗\n║ ║\n╚═╝\n".as_bytes())), ["╔═╗", "║ ║", "╚═╝"]);
    }
}
