//! Writes rendered lines as text with ANSI escape codes, for `--print` and pipes.

use std::fmt::Write as _;
use std::io::{self, Write};

use ratatui::{
    style::{Color, Modifier, Style},
    text::Line,
};

pub fn write_lines(out: &mut impl Write, lines: &[Line], color: bool) -> io::Result<()> {
    for line in lines {
        let mut text = String::new();
        for span in &line.spans {
            let codes = if color { sgr(span.style) } else { String::new() };
            if codes.is_empty() {
                text.push_str(&span.content);
            } else {
                let _ = write!(text, "\x1b[{codes}m{}\x1b[0m", span.content);
            }
        }
        // Trailing spaces only matter when they carry a background colour.
        let text = if color { text.as_str() } else { text.trim_end() };
        writeln!(out, "{text}")?;
    }
    Ok(())
}

/// The SGR parameters for a style, e.g. "1;38;5;236".
fn sgr(style: Style) -> String {
    let mut codes: Vec<String> = Vec::new();
    for (modifier, code) in [
        (Modifier::BOLD, "1"),
        (Modifier::DIM, "2"),
        (Modifier::ITALIC, "3"),
        (Modifier::UNDERLINED, "4"),
        (Modifier::REVERSED, "7"),
        (Modifier::CROSSED_OUT, "9"),
    ] {
        if style.add_modifier.contains(modifier) {
            codes.push(code.into());
        }
    }
    codes.extend(style.fg.and_then(|c| color_code(c, false)));
    codes.extend(style.bg.and_then(|c| color_code(c, true)));
    codes.join(";")
}

fn color_code(color: Color, background: bool) -> Option<String> {
    let (normal, bright, extended) = if background { (40, 100, 48) } else { (30, 90, 38) };
    let code = match color {
        Color::Reset => return None,
        Color::Black => normal,
        Color::Red => normal + 1,
        Color::Green => normal + 2,
        Color::Yellow => normal + 3,
        Color::Blue => normal + 4,
        Color::Magenta => normal + 5,
        Color::Cyan => normal + 6,
        Color::Gray => normal + 7,
        Color::DarkGray => bright,
        Color::LightRed => bright + 1,
        Color::LightGreen => bright + 2,
        Color::LightYellow => bright + 3,
        Color::LightBlue => bright + 4,
        Color::LightMagenta => bright + 5,
        Color::LightCyan => bright + 6,
        Color::White => bright + 7,
        Color::Rgb(r, g, b) => return Some(format!("{extended};2;{r};{g};{b}")),
        Color::Indexed(i) => return Some(format!("{extended};5;{i}")),
    };
    Some(code.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{style::Stylize, text::Span};

    #[test]
    fn styles_become_escape_codes() {
        let lines = [Line::from(vec![
            Span::raw("a "),
            Span::raw("b").bold().light_cyan().on_black(),
        ])];
        let mut out = Vec::new();
        write_lines(&mut out, &lines, true).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "a \x1b[1;96;40mb\x1b[0m\n");
    }

    #[test]
    fn no_codes_without_color() {
        let lines = [Line::from(Span::raw("plain  ").italic())];
        let mut out = Vec::new();
        write_lines(&mut out, &lines, false).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "plain\n");
    }
}
