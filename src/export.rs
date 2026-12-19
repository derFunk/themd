//! Rendered lines as HTML or SVG, for theme previews on the web and `--format html|svg`.
//!
//! Terminal colour names have no fixed RGB values; here they get the VGA palette, which
//! is what BBS art was drawn for. Block characters (`█▀▄▌▐`, quadrants, shades, eighths)
//! become rectangles in SVG, so big headings join up without gaps in every font.

use std::fmt::Write as _;

use ratatui::{
    style::{Color, Modifier, Style},
    text::Line,
};
use unicode_width::UnicodeWidthChar;

/// An RGB colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    fn css(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

/// The VGA text-mode colours in ANSI order (black, red, green, yellow, blue, …).
const VGA: [Rgb; 16] = [
    Rgb(0x00, 0x00, 0x00),
    Rgb(0xaa, 0x00, 0x00),
    Rgb(0x00, 0xaa, 0x00),
    Rgb(0xaa, 0x55, 0x00),
    Rgb(0x00, 0x00, 0xaa),
    Rgb(0xaa, 0x00, 0xaa),
    Rgb(0x00, 0xaa, 0xaa),
    Rgb(0xaa, 0xaa, 0xaa),
    Rgb(0x55, 0x55, 0x55),
    Rgb(0xff, 0x55, 0x55),
    Rgb(0x55, 0xff, 0x55),
    Rgb(0xff, 0xff, 0x55),
    Rgb(0x55, 0x55, 0xff),
    Rgb(0xff, 0x55, 0xff),
    Rgb(0x55, 0xff, 0xff),
    Rgb(0xff, 0xff, 0xff),
];

/// Page colours and the size of one character cell.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Text without a colour of its own.
    pub fg: Rgb,
    /// The page.
    pub bg: Rgb,
    /// Cell width and height in pixels (SVG only). 8×16 is the VGA text cell.
    pub cell: (u32, u32),
}

impl Default for Options {
    fn default() -> Self {
        Self {
            fg: VGA[7],
            bg: VGA[0],
            cell: (8, 16),
        }
    }
}

/// The RGB value of a terminal colour; `None` for the terminal's default.
pub fn rgb(color: Color) -> Option<Rgb> {
    Some(match color {
        Color::Reset => return None,
        Color::Black => VGA[0],
        Color::Red => VGA[1],
        Color::Green => VGA[2],
        Color::Yellow => VGA[3],
        Color::Blue => VGA[4],
        Color::Magenta => VGA[5],
        Color::Cyan => VGA[6],
        Color::Gray => VGA[7],
        Color::DarkGray => VGA[8],
        Color::LightRed => VGA[9],
        Color::LightGreen => VGA[10],
        Color::LightYellow => VGA[11],
        Color::LightBlue => VGA[12],
        Color::LightMagenta => VGA[13],
        Color::LightCyan => VGA[14],
        Color::White => VGA[15],
        Color::Rgb(r, g, b) => Rgb(r, g, b),
        Color::Indexed(i) => indexed(i),
    })
}

/// The xterm 256-colour palette, with VGA colours for the first 16.
fn indexed(i: u8) -> Rgb {
    match i {
        0..=15 => VGA[usize::from(i)],
        16..=231 => {
            let level = |n: u8| if n == 0 { 0 } else { 55 + 40 * n };
            let n = i - 16;
            Rgb(level(n / 36), level(n / 6 % 6), level(n % 6))
        }
        232..=255 => {
            let v = 8 + 10 * (i - 232);
            Rgb(v, v, v)
        }
    }
}

/// Foreground and background of a style, with reverse video applied.
fn colors(style: Style, options: &Options) -> (Rgb, Option<Rgb>) {
    let fg = style.fg.and_then(rgb);
    let bg = style.bg.and_then(rgb);
    if style.add_modifier.contains(Modifier::REVERSED) {
        (bg.unwrap_or(options.bg), Some(fg.unwrap_or(options.fg)))
    } else {
        (fg.unwrap_or(options.fg), bg)
    }
}

/// Text for HTML and XML: special characters escaped, control characters left out.
fn escape(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
}

fn font_css(style: Style) -> String {
    let mut css = String::new();
    let m = style.add_modifier;
    if m.contains(Modifier::BOLD) {
        css.push_str("font-weight:bold;");
    }
    if m.contains(Modifier::ITALIC) {
        css.push_str("font-style:italic;");
    }
    if m.contains(Modifier::DIM) {
        css.push_str("opacity:.6;");
    }
    match (m.contains(Modifier::UNDERLINED), m.contains(Modifier::CROSSED_OUT)) {
        (true, true) => css.push_str("text-decoration:underline line-through;"),
        (true, false) => css.push_str("text-decoration:underline;"),
        (false, true) => css.push_str("text-decoration:line-through;"),
        (false, false) => {}
    }
    css
}

const FONTS: &str = "ui-monospace,'DejaVu Sans Mono',Menlo,Consolas,monospace";

/// The lines as a `<pre>` block with inline styles. It needs no style sheet and is safe to
/// put into a page as it is.
pub fn html(lines: &[Line], options: &Options) -> String {
    let mut out = format!(
        "<pre class=\"themd\" style=\"margin:0;padding:1em;line-height:1.15;font-family:{FONTS};color:{};background:{}\">",
        options.fg.css(),
        options.bg.css()
    );
    for line in lines {
        for span in &line.spans {
            let style = line.style.patch(span.style);
            let (fg, bg) = colors(style, options);
            let mut css = String::new();
            if fg != options.fg {
                let _ = write!(css, "color:{};", fg.css());
            }
            if let Some(bg) = bg {
                let _ = write!(css, "background:{};", bg.css());
            }
            css.push_str(&font_css(style));
            if css.is_empty() {
                escape(&mut out, &span.content);
            } else {
                let _ = write!(out, "<span style=\"{css}\">");
                escape(&mut out, &span.content);
                out.push_str("</span>");
            }
        }
        out.push('\n');
    }
    out.push_str("</pre>");
    out
}

/// One character cell of a line.
struct Cell {
    col: u32,
    width: u32,
    ch: char,
    style: Style,
}

fn cells(line: &Line) -> Vec<Cell> {
    let mut out = Vec::new();
    let mut col = 0;
    for span in &line.spans {
        let style = line.style.patch(span.style);
        for ch in span.content.chars().filter(|c| !c.is_control()) {
            let width = u32::try_from(ch.width().unwrap_or(0)).unwrap_or(0);
            if width == 0 {
                continue;
            }
            out.push(Cell { col, width, ch, style });
            col += width;
        }
    }
    out
}

/// Part of a block character, in eighths of the cell: x, y, width, height and opacity.
type Rect = (u32, u32, u32, u32, f32);

/// The rectangles that draw a block character.
fn block(ch: char) -> Option<&'static [Rect]> {
    const F: f32 = 1.0;
    Some(match ch {
        '█' => &[(0, 0, 8, 8, F)],
        '▀' => &[(0, 0, 8, 4, F)],
        '▄' => &[(0, 4, 8, 4, F)],
        '▌' => &[(0, 0, 4, 8, F)],
        '▐' => &[(4, 0, 4, 8, F)],
        '░' => &[(0, 0, 8, 8, 0.25)],
        '▒' => &[(0, 0, 8, 8, 0.5)],
        '▓' => &[(0, 0, 8, 8, 0.75)],
        '▘' => &[(0, 0, 4, 4, F)],
        '▝' => &[(4, 0, 4, 4, F)],
        '▖' => &[(0, 4, 4, 4, F)],
        '▗' => &[(4, 4, 4, 4, F)],
        '▚' => &[(0, 0, 4, 4, F), (4, 4, 4, 4, F)],
        '▞' => &[(4, 0, 4, 4, F), (0, 4, 4, 4, F)],
        '▙' => &[(0, 0, 4, 8, F), (4, 4, 4, 4, F)],
        '▟' => &[(4, 0, 4, 8, F), (0, 4, 4, 4, F)],
        '▛' => &[(0, 0, 8, 4, F), (0, 4, 4, 4, F)],
        '▜' => &[(0, 0, 8, 4, F), (4, 4, 4, 4, F)],
        '▔' => &[(0, 0, 8, 1, F)],
        '▁' => &[(0, 7, 8, 1, F)],
        '▂' => &[(0, 6, 8, 2, F)],
        '▃' => &[(0, 5, 8, 3, F)],
        '▅' => &[(0, 3, 8, 5, F)],
        '▆' => &[(0, 2, 8, 6, F)],
        '▇' => &[(0, 1, 8, 7, F)],
        '▏' => &[(0, 0, 1, 8, F)],
        '▎' => &[(0, 0, 2, 8, F)],
        '▍' => &[(0, 0, 3, 8, F)],
        '▋' => &[(0, 0, 5, 8, F)],
        '▊' => &[(0, 0, 6, 8, F)],
        '▉' => &[(0, 0, 7, 8, F)],
        '▕' => &[(7, 0, 1, 8, F)],
        _ => return None,
    })
}

/// The lines as a standalone SVG picture, one cell per character: like a screenshot of a
/// terminal, but sharp at any size.
pub fn svg(lines: &[Line], options: &Options) -> String {
    let (cw, ch) = options.cell;
    let rows: Vec<Vec<Cell>> = lines.iter().map(cells).collect();
    let cols = rows
        .iter()
        .filter_map(|r| r.last().map(|c| c.col + c.width))
        .max()
        .unwrap_or(0);
    let width = cols * cw;
    let height = u32::try_from(rows.len()).unwrap_or(u32::MAX) * ch;
    let font_size = f64::from(ch) * 0.8;
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\" \
         font-family=\"{FONTS}\" font-size=\"{font_size}\" shape-rendering=\"crispEdges\">\
         <rect width=\"100%\" height=\"100%\" fill=\"{}\"/>",
        options.bg.css()
    );
    let mut top = 0;
    for row in &rows {
        backgrounds(&mut out, row, top, options);
        blocks(&mut out, row, top, options);
        texts(&mut out, row, top, options);
        top += ch;
    }
    out.push_str("</svg>\n");
    out
}

/// One rectangle per run of cells with the same background colour.
fn backgrounds(out: &mut String, row: &[Cell], top: u32, options: &Options) {
    let (cw, ch) = options.cell;
    let mut i = 0;
    while i < row.len() {
        let (_, bg) = colors(row[i].style, options);
        let mut j = i + 1;
        while j < row.len() && colors(row[j].style, options).1 == bg && row[j].col == row[j - 1].col + row[j - 1].width
        {
            j += 1;
        }
        if let Some(bg) = bg {
            let end = row[j - 1].col + row[j - 1].width;
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{top}\" width=\"{}\" height=\"{ch}\" fill=\"{}\"/>",
                row[i].col * cw,
                (end - row[i].col) * cw,
                bg.css()
            );
        }
        i = j;
    }
}

/// Block characters as rectangles.
fn blocks(out: &mut String, row: &[Cell], top: u32, options: &Options) {
    let (cw, ch) = options.cell;
    for cell in row {
        let Some(rects) = block(cell.ch) else { continue };
        let (fg, _) = colors(cell.style, options);
        for &(x, y, w, h, opacity) in rects {
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"",
                cell.col * cw + x * cw / 8,
                top + y * ch / 8,
                w * cw * cell.width / 8,
                h * ch / 8,
                fg.css()
            );
            if opacity < 1.0 {
                let _ = write!(out, " fill-opacity=\"{opacity}\"");
            }
            out.push_str("/>");
        }
    }
}

/// Text: one element per run of cells with the same style, stretched to the cells so it
/// lines up whatever font the viewer has.
fn texts(out: &mut String, row: &[Cell], top: u32, options: &Options) {
    let (cw, ch) = options.cell;
    let mut i = 0;
    while i < row.len() {
        if block(row[i].ch).is_some() || row[i].ch == ' ' {
            i += 1;
            continue;
        }
        let style = row[i].style;
        let mut j = i + 1;
        while j < row.len()
            && row[j].style == style
            && block(row[j].ch).is_none()
            && row[j].col == row[j - 1].col + row[j - 1].width
        {
            j += 1;
        }
        // Trailing spaces only stretch the text.
        while j > i + 1 && row[j - 1].ch == ' ' {
            j -= 1;
        }
        let (fg, _) = colors(style, options);
        let start = row[i].col;
        let end = row[j - 1].col + row[j - 1].width;
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" textLength=\"{}\" lengthAdjust=\"spacingAndGlyphs\" xml:space=\"preserve\" fill=\"{}\"",
            start * cw,
            f64::from(top) + f64::from(ch) * 0.78,
            (end - start) * cw,
            fg.css()
        );
        let css = font_css(style);
        if !css.is_empty() {
            let _ = write!(out, " style=\"{css}\"");
        }
        out.push('>');
        let text: String = row[i..j].iter().map(|c| c.ch).collect();
        escape(out, &text);
        out.push_str("</text>");
        i = j;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{style::Stylize, text::Span};

    #[test]
    fn html_escapes_and_colours() {
        let lines = [Line::from(vec![
            Span::raw("a<b> & "),
            Span::raw("c").bold().light_cyan(),
        ])];
        let html = html(&lines, &Options::default());
        assert!(html.contains("a&lt;b&gt; &amp; "), "{html}");
        assert!(
            html.contains("<span style=\"color:#55ffff;font-weight:bold;\">c</span>"),
            "{html}"
        );
        assert!(html.starts_with("<pre") && html.ends_with("</pre>"));
    }

    #[test]
    fn svg_draws_blocks_as_rectangles() {
        let lines = [
            Line::from(vec![Span::raw("█▀").red(), Span::raw(" Hi ").on_blue()]),
            Line::from("\u{1b}[31mx"),
        ];
        let svg = svg(&lines, &Options::default());
        assert!(svg.contains("width=\"48\" height=\"32\""), "6 columns, 2 rows: {svg}");
        assert!(
            svg.contains("<rect x=\"0\" y=\"0\" width=\"8\" height=\"16\" fill=\"#aa0000\"/>"),
            "{svg}"
        );
        assert!(
            svg.contains("<rect x=\"8\" y=\"0\" width=\"8\" height=\"8\" fill=\"#aa0000\"/>"),
            "{svg}"
        );
        assert!(svg.contains("fill=\"#0000aa\""), "background of ' Hi ': {svg}");
        assert!(svg.contains(">Hi</text>"), "{svg}");
        assert!(!svg.contains('\u{1b}'), "no control characters");
    }

    #[test]
    fn palette() {
        assert_eq!(rgb(Color::Reset), None);
        assert_eq!(rgb(Color::Indexed(196)), Some(Rgb(255, 0, 0)));
        assert_eq!(rgb(Color::Indexed(232)), Some(Rgb(8, 8, 8)));
        assert_eq!(rgb(Color::Indexed(9)), Some(VGA[9]));
    }
}
