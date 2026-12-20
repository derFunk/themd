//! Themes: TOML files that choose heading fonts, colours and symbols.
//!
//! A theme only needs the values it changes. Everything else comes from the theme named in
//! `extends`, or from the built-in `default` theme.

mod color;
mod locate;
mod resolve;
mod schema;

use anyhow::{Context, Result};
use ratatui::style::{Color, Style};

pub use color::parse_color;
pub use locate::{THEME_FILE, available, font_specs_mut, frame_specs_mut, is_plain_name, own_value};
use schema::BorderKind;
pub use schema::HAlign;

use std::path::Path;

use crate::{env::Env, files::Files, font::BigFont, frame::Frame};

// ---------------------------------------------------------------------------------------
// The resolved theme that the renderer uses.

pub struct Heading {
    /// Fonts to try in order; plain styled text is the last fallback.
    pub fonts: Vec<Box<dyn BigFont>>,
    pub align: HAlign,
    pub uppercase: bool,
    /// Draw colour fonts in their own colours (through the palette) instead of `style`.
    pub font_colors: bool,
    pub style: Style,
    /// Empty lines above and below the heading, in addition to the one between all blocks.
    pub space_before: usize,
    pub space_after: usize,
}

pub struct Styles {
    pub text: Style,
    pub strong: Style,
    pub emphasis: Style,
    pub strike: Style,
    pub code: Style,
    pub link: Style,
    pub quote: Style,
    pub quote_bar: Style,
    pub code_block: Style,
    pub code_lang: Style,
    pub bullet: Style,
    pub rule: Style,
    pub table_border: Style,
    pub table_header: Style,
    pub status_bar: Style,
}

pub struct Border {
    pub top_left: char,
    pub top_right: char,
    pub bottom_left: char,
    pub bottom_right: char,
    pub horizontal: char,
    pub vertical: char,
    pub top_t: char,
    pub bottom_t: char,
    pub left_t: char,
    pub right_t: char,
    pub cross: char,
}

impl Border {
    fn of(kind: BorderKind) -> Self {
        let chars = match kind {
            BorderKind::Single => "┌┐└┘─│┬┴├┤┼",
            BorderKind::Rounded => "╭╮╰╯─│┬┴├┤┼",
            BorderKind::Double => "╔╗╚╝═║╦╩╠╣╬",
            BorderKind::Heavy => "┏┓┗┛━┃┳┻┣┫╋",
            BorderKind::Ascii => "++++-|+++++",
        };
        let c: Vec<char> = chars.chars().collect();
        Self {
            top_left: c[0],
            top_right: c[1],
            bottom_left: c[2],
            bottom_right: c[3],
            horizontal: c[4],
            vertical: c[5],
            top_t: c[6],
            bottom_t: c[7],
            left_t: c[8],
            right_t: c[9],
            cross: c[10],
        }
    }
}

pub struct Symbols {
    pub bullets: Vec<String>,
    pub quote_bar: String,
    pub rule: String,
    pub task_done: String,
    pub task_open: String,
    pub ellipsis: String,
    pub border: Border,
}

impl Symbols {
    fn ascii() -> Self {
        Self {
            bullets: vec!["*".into(), "-".into(), "+".into()],
            quote_bar: "|".into(),
            rule: "-".into(),
            task_done: "[x]".into(),
            task_open: "[ ]".into(),
            ellipsis: "~".into(),
            border: Border::of(BorderKind::Ascii),
        }
    }
}

pub struct Theme {
    pub name: String,
    /// Only ASCII characters: for non-UTF-8 terminals and `--ascii`.
    pub ascii: bool,
    /// Widest the text gets in the viewer; 0 means the terminal width.
    pub max_width: u16,
    /// Empty columns left and right in the viewer.
    pub margin: u16,
    /// The 16 DOS colours that colour fonts use, in DOS order (black, blue, green, …).
    pub palette: [Color; 16],
    /// h1 to h6.
    pub headings: Vec<Heading>,
    /// Frames to try around the document, most decorated first.
    pub frames: Vec<Frame>,
    /// Colour for frame parts that have no colour of their own.
    pub frame_style: Style,
    pub frame_colors: bool,
    /// Empty columns left and right inside code blocks (fewer in narrow windows).
    pub code_padding: usize,
    /// Empty rows above and below the code inside code blocks.
    pub code_padding_y: usize,
    pub styles: Styles,
    pub symbols: Symbols,
}

/// Loads the theme of a theme package from `files`, where the package folder is `dir`.
/// Reads nothing from the disk or the environment: fonts and frames must be in `files`.
pub fn load_package(files: &dyn Files, dir: &Path, ascii: bool) -> Result<Theme> {
    let src = crate::files::read_string(files, &dir.join(THEME_FILE))?;
    let value = locate::package_value(&src, dir)?;
    let file: schema::ThemeFile = value.try_into().context("invalid theme")?;
    // Paths are already full, so the folder is not needed again.
    resolve::resolve(file, None, ascii, files).context("invalid theme")
}

/// Names of the built-in themes, in the order `themd --list-themes` shows them.
pub fn builtin_names() -> impl Iterator<Item = &'static str> {
    locate::BUILTIN.iter().map(|(name, _)| *name)
}

/// Loads a theme by name (own themes first, then built-in) or by path to a `.toml` file.
pub fn load(env: &Env, name: &str, ascii: bool) -> Result<Theme> {
    let (value, dir) = locate::load_value(env, name, 0)?;
    let file: schema::ThemeFile = value.try_into().with_context(|| format!("invalid theme '{name}'"))?;
    resolve::resolve(file, dir.as_deref(), ascii, &crate::files::Disk)
        .with_context(|| format!("invalid theme '{name}'"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use locate::BUILTIN;
    use std::fs;

    #[test]
    fn builtin_themes_load() {
        for (name, _) in BUILTIN {
            let theme = load(&Env::isolated(), name, false).unwrap();
            assert_eq!(theme.headings.len(), 6);
            assert!(!theme.headings[0].fonts.is_empty(), "{name} h1 has no font");
        }
    }

    #[test]
    fn ascii_mode_drops_block_fonts() {
        let theme = load(&Env::isolated(), "default", true).unwrap();
        assert!(theme.ascii);
        assert_eq!(theme.symbols.bullets[0], "*");
        // h1–h3 use block fonts in the default theme; they get FIGlet instead.
        assert!(!theme.headings[0].fonts.is_empty());
        assert!(theme.headings[3].fonts.is_empty());
    }

    #[test]
    fn partial_theme_extends_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mine.toml");
        fs::write(&path, "name = \"mine\"\n[heading.h1]\ncolor = \"#ff8000\"\n").unwrap();
        let theme = load(&Env::isolated(), path.to_str().unwrap(), false).unwrap();
        assert_eq!(theme.name, "mine");
        assert_eq!(theme.headings[0].style.fg, Some(Color::Rgb(255, 128, 0)));
        // Fonts and everything else still come from the default theme.
        assert!(!theme.headings[0].fonts.is_empty());
        assert_eq!(theme.max_width, 100);
    }

    #[test]
    fn colours() {
        assert_eq!(parse_color("Light-Cyan").unwrap(), Color::LightCyan);
        assert_eq!(parse_color("236").unwrap(), Color::Indexed(236));
        assert!(parse_color("chartreuse").is_err());
    }
}
