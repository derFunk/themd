//! `themd --fonts`: samples of the fonts in a file, with the spec to put in a theme.

use anyhow::Result;
use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::{
    files::Disk,
    font::{self, Art, BigFont, FontSpec, tdf},
    render,
    theme::Theme,
};

/// `arg` is a `.tdf` file (optionally `#index` or `#name`), a `.flf` file, `builtin`,
/// or any font spec.
pub fn fonts(arg: &str, sample: &str, theme: &Theme, width: usize) -> Result<Vec<Line<'static>>> {
    let spec = spec_for(arg)?;
    let mut out = Vec::new();
    let (file, selector) = match &spec {
        FontSpec::Tdf { path, selector } => (path.as_str(), selector.as_deref()),
        FontSpec::TdfBuiltin => ("builtin", None),
        _ => {
            let font = spec.load(None, &Disk)?;
            sample_lines(&mut out, &spec.to_string(), font.as_ref(), sample, theme, width);
            render::sanitize(&mut out);
            return Ok(out);
        }
    };
    // A TheDraw file holds several fonts: show them all, or the one the selector picks.
    let fonts = tdf::read_fonts(file, None, &Disk)?;
    let wanted = |i: usize, font: &tdf::TdfFont| match selector {
        None => true,
        Some(sel) => sel
            .parse::<usize>()
            .map_or_else(|_| font.name.eq_ignore_ascii_case(sel), |n| n == i),
    };
    let mut shown = 0;
    for (i, font) in fonts.iter().enumerate().filter(|(i, f)| wanted(*i, f)) {
        shown += 1;
        let arrow = if theme.ascii { "->" } else { "→" };
        let title = format!(
            "#{i} {}  ({}, {} characters)  {arrow}  tdf:{file}#{i}",
            font.name,
            font.kind.name(),
            font.glyph_count()
        );
        sample_lines(&mut out, &title, font, sample, theme, width);
    }
    if shown == 0 {
        anyhow::bail!(
            "no font '{}' in {file} ({} fonts in the file)",
            selector.unwrap_or(""),
            fonts.len()
        );
    }
    render::sanitize(&mut out);
    Ok(out)
}

/// A short document that shows every part of a theme: headings, text styles, lists, a
/// quote, code, a table and a rule. `themd --demo` and theme previews use it.
pub const DEMO: &str = include_str!("demo.md");

/// The demo document in `theme`, `width` columns wide and framed like in the viewer.
pub fn demo(theme: &Theme, width: usize) -> Vec<Line<'static>> {
    let doc = crate::markdown::parse(DEMO);
    let max_width = usize::from(theme.max_width);
    render::render_page(&doc, theme, width, max_width, true).0.lines
}

/// `--fonts` also takes bare file names: `acid.tdf#2`, `big.flf` or `builtin`.
fn spec_for(arg: &str) -> Result<FontSpec> {
    if ["tdf:", "figlet:", "bitmap:"].iter().any(|kind| arg.starts_with(kind)) {
        return arg.parse();
    }
    let file = arg.rsplit_once('#').map_or(arg, |(file, _)| file);
    if file == "builtin" || font::has_extension(file, "tdf") {
        format!("tdf:{arg}").parse()
    } else if font::has_extension(arg, "flf") {
        Ok(FontSpec::Figlet(arg.into()))
    } else {
        arg.parse()
    }
}

fn sample_lines(
    out: &mut Vec<Line<'static>>,
    title: &str,
    font: &dyn BigFont,
    sample: &str,
    theme: &Theme,
    width: usize,
) {
    let title_style = theme.styles.table_header.add_modifier(Modifier::BOLD);
    out.push(Line::from(Span::styled(title.to_string(), title_style)));
    out.push(Line::default());
    let heading_style = theme.headings[0].style;
    let dim = Style::default().add_modifier(Modifier::DIM);

    // Show what the font can draw, and say what it can't.
    let (drawable, missing): (Vec<char>, Vec<char>) = sample
        .chars()
        .partition(|&c| c == ' ' || font.render(&c.to_string()).is_some());
    let sample: String = drawable.into_iter().collect();
    if !missing.is_empty() {
        let mut list: Vec<String> = missing.iter().map(char::to_string).collect();
        list.dedup();
        out.push(Line::from(Span::styled(
            format!("(no characters for: {})", list.join(" ")),
            dim,
        )));
    }

    // Headings switch fonts when a word doesn't fit; a preview breaks the word instead.
    let rows = font::render_wrapped(font, sample.trim(), width).or_else(|| letter_rows(font, sample.trim(), width));
    match rows {
        Some(rows) => {
            for art in rows {
                out.extend(render::art_lines(&art, heading_style, Some(&theme.palette)));
            }
        }
        None => out.push(Line::from(Span::styled(
            "(a single letter is wider than the terminal)",
            dim,
        ))),
    }
    out.push(Line::default());
}

/// Rows of big text with as many letters per row as fit, ignoring word boundaries.
fn letter_rows(font: &dyn BigFont, text: &str, width: usize) -> Option<Vec<Art>> {
    let letters: Vec<char> = text.chars().filter(|c| *c != ' ').collect();
    let mut rows = Vec::new();
    let mut start = 0;
    while start < letters.len() {
        let mut best = None;
        for end in start + 1..=letters.len() {
            let art = font.render(&letters[start..end].iter().collect::<String>())?;
            if art.width() > width {
                break;
            }
            best = Some((end, art));
        }
        let (end, art) = best?;
        rows.push(art);
        start = end;
    }
    (!rows.is_empty()).then_some(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    #[test]
    fn bare_file_names_become_specs() {
        assert_eq!(spec_for("a.TDF#2").unwrap().to_string(), "tdf:a.TDF#2");
        assert_eq!(spec_for("builtin").unwrap(), FontSpec::TdfBuiltin);
        assert_eq!(spec_for("big.flf").unwrap().to_string(), "figlet:big.flf");
        assert_eq!(spec_for("bitmap:half").unwrap().to_string(), "bitmap:half");
        assert!(spec_for("nonsense").is_err());
    }

    #[test]
    fn narrow_terminal_breaks_words_into_letters() {
        let theme = theme::load(&crate::env::Env::isolated(), "default", false).unwrap();
        // "Hello" in bitmap:full is far wider than 40 columns.
        let lines = fonts("bitmap:full", "Hello 1", &theme, 40).unwrap();
        let text: Vec<String> = lines
            .iter()
            .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect())
            .collect();
        assert!(
            text.iter()
                .all(|l| unicode_width::UnicodeWidthStr::width(l.as_str()) <= 40),
            "{text:#?}"
        );
        assert!(text.iter().any(|l| l.contains('█')));
        assert!(!text.iter().any(|l| l.contains("wider than")));
    }
}
