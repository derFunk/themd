//! `FIGlet` fonts (`.flf`), through the `figlet-rs` crate.

use std::path::{Path, PathBuf};

use crate::files::{self, Files};

use anyhow::{Context, Result, anyhow};
use figlet_rs::FIGfont;

use super::{Art, BigFont};

pub struct FigletFont {
    font: FIGfont,
}

impl FigletFont {
    /// `arg` is empty or `standard` for the built-in font, otherwise a path to an `.flf` file.
    pub fn load(arg: &str, base_dir: Option<&Path>, files: &dyn Files) -> Result<Self> {
        let font = if arg.is_empty() || arg == "standard" {
            FIGfont::standard()
        } else {
            let mut path = PathBuf::from(arg);
            if path.is_relative() {
                if let Some(dir) = base_dir {
                    path = dir.join(path);
                }
            }
            let src = files::read_string(files, &path).with_context(|| format!("cannot load FIGlet font '{arg}'"))?;
            FIGfont::from_content(&src)
        }
        .map_err(|e| anyhow!("cannot load FIGlet font '{arg}': {e}"))?;
        Ok(Self { font })
    }
}

/// Every `FIGlet` font must contain printable ASCII and these seven German letters.
fn supported(c: char) -> bool {
    (' '..='~').contains(&c) || "ÄÖÜäöüß".contains(c)
}

impl BigFont for FigletFont {
    fn render(&self, text: &str) -> Option<Art> {
        if text.is_empty() || !text.chars().all(supported) {
            return None;
        }
        let figure = self.font.convert(text)?;
        let mut lines: Vec<String> = figure.to_string().lines().map(|l| l.trim_end().to_string()).collect();
        while lines.last().is_some_and(std::string::String::is_empty) {
            lines.pop();
        }
        while lines.first().is_some_and(std::string::String::is_empty) {
            lines.remove(0);
        }
        (!lines.is_empty()).then(|| Art::from_strings(lines))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_font_renders_ascii() {
        let font = FigletFont::load("standard", None, &crate::files::Disk).unwrap();
        let art = font.render("Hi").unwrap();
        assert!(art.lines.len() >= 4);
        assert!(art.text().iter().all(|l| l.is_ascii() && !l.contains('$')));
    }

    #[test]
    fn rejects_characters_outside_the_font() {
        let font = FigletFont::load("", None, &crate::files::Disk).unwrap();
        assert!(font.render("日本").is_none());
    }
}
