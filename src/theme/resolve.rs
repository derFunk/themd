//! Turning a merged theme file into the [`Theme`] the renderer uses: loading fonts and
//! frames, and parsing colours and styles.

use std::path::Path;

use anyhow::{Context, Result, bail};
use ratatui::style::{Color, Modifier, Style};

use super::{
    Border, Heading, Styles, Symbols, Theme,
    color::parse_color,
    schema::{StyleDef, SymbolsDef, ThemeFile},
};
use crate::{
    files::Files,
    font::{self, BigFont},
    frame::FrameSpec,
};

pub(super) fn resolve(file: ThemeFile, dir: Option<&Path>, ascii: bool, files: &dyn Files) -> Result<Theme> {
    let h = file.heading;
    let mut headings = Vec::with_capacity(6);
    for (i, def) in [h.h1, h.h2, h.h3, h.h4, h.h5, h.h6].into_iter().enumerate() {
        let context = || format!("heading.h{}", i + 1);
        let mut fonts: Vec<Box<dyn BigFont>> = Vec::new();
        for spec in &def.fonts {
            if spec == "text" {
                break;
            }
            // Block characters are not ASCII; FIGlet fonts usually are.
            if ascii && !spec.starts_with("figlet") {
                continue;
            }
            fonts.push(font::load(spec, dir, files).with_context(context)?);
        }
        // A big heading stays big in ASCII mode: the standard FIGlet font is pure ASCII.
        if ascii && fonts.is_empty() && def.fonts.first().is_some_and(|f| f != "text") {
            fonts.push(font::load("figlet:standard", None, files)?);
        }
        let style = style(&def.style).with_context(context)?;
        headings.push(Heading {
            fonts,
            align: def.align,
            uppercase: def.uppercase,
            font_colors: def.font_colors,
            style,
            space_before: usize::from(def.space_before),
            space_after: usize::from(def.space_after),
        });
    }

    let mut frames = Vec::new();
    for spec in &file.frame.frames {
        let Some(frame) = FrameSpec::from(spec.as_str())
            .load(dir, files)
            .context("frame.frames")?
        else {
            break;
        };
        if !ascii || frame.is_ascii() {
            frames.push(frame);
        }
    }
    let frame_style = style(&file.frame.style).context("frame")?;

    if file.palette.len() != 16 {
        bail!("palette needs 16 colours, it has {}", file.palette.len());
    }
    let mut palette = [Color::Reset; 16];
    for (slot, name) in palette.iter_mut().zip(&file.palette) {
        *slot = parse_color(name).context("palette")?;
    }

    let s = &file.styles;
    let st = |name: &str, def: &StyleDef| style(def).with_context(|| format!("styles.{name}"));
    let styles = Styles {
        text: st("text", &s.text)?,
        strong: st("strong", &s.strong)?,
        emphasis: st("emphasis", &s.emphasis)?,
        strike: st("strike", &s.strike)?,
        code: st("code", &s.code)?,
        link: st("link", &s.link)?,
        quote: st("quote", &s.quote)?,
        quote_bar: st("quote_bar", &s.quote_bar)?,
        code_block: st("code_block", &s.code_block)?,
        code_lang: st("code_lang", &s.code_lang)?,
        bullet: st("bullet", &s.bullet)?,
        rule: st("rule", &s.rule)?,
        table_border: st("table_border", &s.table_border)?,
        table_header: st("table_header", &s.table_header)?,
        status_bar: st("status_bar", &s.status_bar)?,
    };

    let symbols = if ascii { Symbols::ascii() } else { symbols(file.symbols) };

    Ok(Theme {
        name: file.name,
        ascii,
        max_width: file.max_width,
        margin: file.margin,
        palette,
        headings,
        frames,
        frame_style,
        frame_colors: file.frame.colors,
        code_padding: usize::from(file.code.padding),
        code_padding_y: usize::from(file.code.padding_y),
        styles,
        symbols,
    })
}

/// The theme's symbols, with defaults for the ones it leaves out.
fn symbols(sym: SymbolsDef) -> Symbols {
    let or = |value: String, fallback: &str| if value.is_empty() { fallback.to_string() } else { value };
    Symbols {
        bullets: if sym.bullets.is_empty() {
            vec!["•".into()]
        } else {
            sym.bullets
        },
        quote_bar: or(sym.quote_bar, "▌"),
        rule: or(sym.rule, "─"),
        task_done: or(sym.task_done, "[x]"),
        task_open: or(sym.task_open, "[ ]"),
        ellipsis: or(sym.ellipsis, "…"),
        border: Border::of(sym.table_border),
    }
}

fn style(def: &StyleDef) -> Result<Style> {
    let mut style = Style::default();
    if let Some(color) = &def.color {
        style = style.fg(parse_color(color)?);
    }
    if let Some(color) = &def.bg {
        style = style.bg(parse_color(color)?);
    }
    let flags = [
        (def.bold, Modifier::BOLD),
        (def.italic, Modifier::ITALIC),
        (def.underline, Modifier::UNDERLINED),
        (def.strike, Modifier::CROSSED_OUT),
        (def.dim, Modifier::DIM),
    ];
    for (on, modifier) in flags {
        if on {
            style = style.add_modifier(modifier);
        }
    }
    Ok(style)
}
