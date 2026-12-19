//! Big fonts for headings. Every font format implements [`BigFont`]; themes refer to fonts
//! with a spec string such as `figlet:standard` or `bitmap:half:bold`.

mod bitmap;
pub mod cp437;
mod figlet;
mod spec;
pub mod tdf;

use std::path::Path;

use anyhow::Result;
use unicode_width::UnicodeWidthStr;

pub use bitmap::BitmapFont;
pub use figlet::FigletFont;
pub use spec::FontSpec;
pub use tdf::TdfFont;

/// One character of big text. Colours are DOS colour indices (0–15) that the theme's
/// palette turns into terminal colours; `None` means "use the heading's colour" for the
/// foreground and "no background" for the background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtCell {
    pub ch: char,
    pub fg: Option<u8>,
    pub bg: Option<u8>,
}

impl ArtCell {
    pub const BLANK: ArtCell = ArtCell {
        ch: ' ',
        fg: None,
        bg: None,
    };

    pub fn plain(ch: char) -> Self {
        Self { ch, fg: None, bg: None }
    }

    fn is_blank(self) -> bool {
        self.ch == ' ' && self.bg.is_none()
    }
}

/// Big text drawn by a font: rows of cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Art {
    pub lines: Vec<Vec<ArtCell>>,
}

impl Art {
    /// Uncoloured art from text lines.
    pub fn from_strings<S: AsRef<str>>(lines: impl IntoIterator<Item = S>) -> Self {
        Self::from_cells(
            lines
                .into_iter()
                .map(|l| l.as_ref().chars().map(ArtCell::plain).collect())
                .collect(),
        )
    }

    /// Art from rows of cells, without blank cells at line ends or blank rows at the bottom.
    pub fn from_cells(mut lines: Vec<Vec<ArtCell>>) -> Self {
        for line in &mut lines {
            while line.last().is_some_and(|c| c.is_blank()) {
                line.pop();
            }
        }
        while lines.last().is_some_and(Vec::is_empty) {
            lines.pop();
        }
        Self { lines }
    }

    pub fn width(&self) -> usize {
        self.lines
            .iter()
            .map(|l| l.iter().map(|c| c.ch.to_string().width()).sum())
            .max()
            .unwrap_or(0)
    }

    /// The characters without colours, one string per line.
    #[cfg(test)]
    pub fn text(&self) -> Vec<String> {
        self.lines.iter().map(|l| l.iter().map(|c| c.ch).collect()).collect()
    }
}

pub trait BigFont {
    /// Draws one line of text, or returns `None` if the font lacks one of its characters.
    fn render(&self, text: &str) -> Option<Art>;
}

/// Loads a font from a theme spec:
///
/// * `figlet`, `figlet:standard` – the built-in `FIGlet` font
/// * `figlet:path/to/font.flf` – a `FIGlet` font file, relative to the theme's folder
/// * `bitmap:half`, `bitmap:quadrant`, `bitmap:braille`, `bitmap:full`, each optionally `:bold`
/// * `tdf:path/to/fonts.tdf`, optionally `#index` or `#name`; `tdf:builtin` for the sample font
pub fn load(spec: &str, base_dir: Option<&Path>, files: &dyn crate::files::Files) -> Result<Box<dyn BigFont>> {
    spec.parse::<FontSpec>()?.load(base_dir, files)
}

/// Draws `text`, spreading the words over several rows of big text when they don't fit in
/// `width`. Returns `None` if a single word is too wide or a character is missing, so the
/// caller can try the next font in the theme's chain.
pub fn render_wrapped(font: &dyn BigFont, text: &str, width: usize) -> Option<Vec<Art>> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    let mut rows = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let mut best = None;
        for j in i + 1..=words.len() {
            let art = font.render(&words[i..j].join(" "))?;
            if art.width() > width {
                break;
            }
            best = Some((j, art));
        }
        let (next, art) = best?;
        rows.push(art);
        i = next;
    }
    Some(rows)
}

/// Whether `path` ends in `.<ext>`, ignoring case.
pub fn has_extension(path: &str, ext: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

/// Replaces typographic characters that BBS fonts rarely have with plain ASCII ones:
/// dashes, curly quotes, ellipsis, non-breaking spaces, and German umlauts.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '–' | '—' | '‐' | '‑' | '‒' | '−' => out.push('-'),
            '‘' | '’' | '‚' | '′' => out.push('\''),
            '“' | '”' | '„' | '«' | '»' | '″' => out.push('"'),
            '…' => out.push_str("..."),
            '\u{a0}' | '\u{2009}' | '\u{202f}' => out.push(' '),
            'ä' => out.push_str("ae"),
            'ö' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'Ä' => out.push_str("Ae"),
            'Ö' => out.push_str("Oe"),
            'Ü' => out.push_str("Ue"),
            'ß' => out.push_str("ss"),
            _ => out.push(c),
        }
    }
    out
}

/// Leaves out the characters `font` can't draw, then tidies the spaces.
pub fn drop_missing(font: &dyn BigFont, text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|&c| c.is_whitespace() || font.render(&c.to_string()).is_some())
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_typography_and_drops_missing() {
        assert_eq!(fold("Größe – „gut“…"), "Groesse - \"gut\"...");
        let font = BitmapFont::from_spec("half").unwrap();
        assert_eq!(drop_missing(&font, "a ✓ b"), "a b");
    }

    #[test]
    fn wraps_words_onto_rows() {
        let font = BitmapFont::from_spec("half").unwrap();
        let one_row = render_wrapped(&font, "Hi there", 200).unwrap();
        assert_eq!(one_row.len(), 1);
        let two_rows = render_wrapped(&font, "Hi there", 50).unwrap();
        assert_eq!(two_rows.len(), 2);
        assert!(two_rows.iter().all(|a| a.width() <= 50));
    }

    #[test]
    fn gives_up_when_a_word_is_too_wide() {
        let font = BitmapFont::from_spec("half").unwrap();
        assert!(render_wrapped(&font, "Supercalifragilistic", 40).is_none());
    }

    #[test]
    fn unknown_font_type_is_an_error() {
        assert!(load("ttf:foo.ttf", None, &crate::files::Disk).is_err());
        assert!(load("tdf:does-not-exist.tdf", None, &crate::files::Disk).is_err());
        assert!(load("bitmap:huge", None, &crate::files::Disk).is_err());
    }
}
