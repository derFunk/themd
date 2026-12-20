//! Lays out the document as styled terminal lines for a given width.

mod table;
mod text;

pub use text::wrap;
use text::{align, pad, prefix, take_width};

use std::cell::Cell;

use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

use crate::{
    font::{self, Art, ArtCell},
    markdown::{self, Block, Inline, InlineStyle, ListItem},
    theme::Theme,
};

pub struct Rendered {
    pub lines: Vec<Line<'static>>,
    /// Line numbers where top-level headings start, for jumping between them.
    pub headings: Vec<usize>,
}

pub fn render(blocks: &[Block], theme: &Theme, width: usize) -> Rendered {
    let renderer = Renderer {
        theme,
        depth: Cell::new(0),
    };
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut headings = Vec::new();
    for (i, block) in blocks.iter().enumerate() {
        if i > 0 {
            let gap = renderer.gap(&blocks[i - 1], block);
            lines.extend(std::iter::repeat_n(Line::default(), gap));
        }
        if matches!(block, Block::Heading { .. }) {
            headings.push(lines.len());
        }
        lines.extend(renderer.block(block, width, theme.styles.text));
    }
    Rendered { lines, headings }
}

/// Lays out the document for `available` columns, inside the theme's first frame that fits
/// (if `framed`). The text is at most `max_width` wide (0: no limit). Returns the lines and
/// their total width. The lines hold no control characters.
pub fn render_page(
    blocks: &[Block],
    theme: &Theme,
    available: usize,
    max_width: usize,
    framed: bool,
) -> (Rendered, usize) {
    let (mut rendered, width) = layout_page(blocks, theme, available, max_width, framed);
    sanitize(&mut rendered.lines);
    (rendered, width)
}

/// Removes control characters, so nothing from a document, font or frame (such as an
/// escape code hidden in a FIGlet font) can steer the terminal. Tabs become spaces.
pub fn sanitize(lines: &mut [Line<'static>]) {
    for span in lines.iter_mut().flat_map(|line| line.spans.iter_mut()) {
        if span.content.chars().any(char::is_control) {
            let clean: String = span
                .content
                .chars()
                .filter_map(|c| match c {
                    '\t' => Some(' '),
                    c if c.is_control() => None,
                    c => Some(c),
                })
                .collect();
            span.content = clean.into();
        }
    }
}

fn layout_page(blocks: &[Block], theme: &Theme, available: usize, max_width: usize, framed: bool) -> (Rendered, usize) {
    let available = available.max(1);
    let cap = |w: usize| if max_width > 0 { w.min(max_width) } else { w };
    let frame = framed
        .then(|| theme.frames.iter().find(|f| f.fits(available)))
        .flatten();
    let Some(frame) = frame else {
        let width = cap(available);
        return (render(blocks, theme, width), width);
    };
    let text_width = cap(available - frame.overhead());
    let total = text_width + frame.overhead();
    let rendered = render(blocks, theme, text_width);
    let palette = theme.frame_colors.then_some(&theme.palette);
    let (lines, top) = frame.wrap(rendered.lines, total, theme.frame_style, palette);
    let headings = rendered.headings.into_iter().map(|h| h + top).collect();
    (Rendered { lines, headings }, total)
}

/// Removes all colours but keeps bold, italic and so on (for `NO_COLOR`).
pub fn strip_colors(lines: &mut [Line<'static>]) {
    for line in lines {
        line.style.fg = None;
        line.style.bg = None;
        for span in &mut line.spans {
            span.style.fg = None;
            span.style.bg = None;
        }
    }
}

struct Renderer<'a> {
    theme: &'a Theme,
    /// Nesting depth of lists, to pick the bullet.
    depth: Cell<usize>,
}

impl Renderer<'_> {
    fn blocks(&self, blocks: &[Block], width: usize, base: Style, in_item: bool) -> Vec<Line<'static>> {
        let mut out = Vec::new();
        for (i, block) in blocks.iter().enumerate() {
            // A nested list follows its item's text directly.
            if i > 0 && !(in_item && matches!(block, Block::List { .. })) {
                out.extend(std::iter::repeat_n(Line::default(), self.gap(&blocks[i - 1], block)));
            }
            out.extend(self.block(block, width, base));
        }
        out
    }

    /// Empty lines between two blocks: one, or more around headings whose theme asks for
    /// it. Two headings in a row get the larger of their spaces, not the sum.
    fn gap(&self, before: &Block, after: &Block) -> usize {
        let heading = |block: &Block| match block {
            Block::Heading { level, .. } => Some(&self.theme.headings[usize::from(level.clamp(&1, &6) - 1)]),
            _ => None,
        };
        let below = heading(before).map_or(0, |h| h.space_after);
        let above = heading(after).map_or(0, |h| h.space_before);
        1 + below.max(above)
    }

    fn block(&self, block: &Block, width: usize, base: Style) -> Vec<Line<'static>> {
        match block {
            Block::Heading { level, content } => self.heading(*level, content, width),
            Block::Paragraph(content) => wrap(&self.spans(content, base), width),
            Block::Code { lang, text } => self.code(lang.as_deref(), text, width),
            Block::Quote(inner) => {
                let bar = Span::styled(
                    format!("{} ", self.theme.symbols.quote_bar),
                    self.theme.styles.quote_bar,
                );
                let bar_width = bar.content.width();
                let base = base.patch(self.theme.styles.quote);
                let lines = self.blocks(inner, width.saturating_sub(bar_width).max(1), base, false);
                prefix(lines, std::slice::from_ref(&bar), std::slice::from_ref(&bar))
            }
            Block::List { start, items } => self.list(*start, items, width, base),
            Block::Rule => vec![self.rule(width)],
            Block::Table { aligns, header, rows } => self.table(aligns, header, rows, width, base),
        }
    }

    fn inline_style(&self, inline: InlineStyle, base: Style) -> Style {
        let styles = &self.theme.styles;
        let mut style = base;
        for (on, extra) in [
            (inline.strong, styles.strong),
            (inline.emphasis, styles.emphasis),
            (inline.strike, styles.strike),
            (inline.link, styles.link),
            (inline.code, styles.code),
        ] {
            if on {
                style = style.patch(extra);
            }
        }
        style
    }

    fn spans(&self, inlines: &[Inline], base: Style) -> Vec<Span<'static>> {
        inlines
            .iter()
            .map(|i| Span::styled(self.text(&i.text), self.inline_style(i.style, base)))
            .collect()
    }

    /// Document text as it goes on screen. Tabs and other control characters become spaces,
    /// since the terminal would decide their width. In ASCII mode typography is folded (`–`
    /// to `-`, `ä` to `ae`) and anything else outside ASCII becomes `?`.
    fn text(&self, text: &str) -> String {
        let text = if self.theme.ascii {
            font::fold(text)
        } else {
            text.to_string()
        };
        text.chars()
            .map(|c| match c {
                '\n' => c,
                c if c.is_control() => ' ',
                c if self.theme.ascii && !c.is_ascii() => '?',
                c => c,
            })
            .collect()
    }

    fn heading(&self, level: u8, content: &[Inline], width: usize) -> Vec<Line<'static>> {
        let heading = &self.theme.headings[usize::from(level.clamp(1, 6) - 1)];
        let mut text = markdown::plain_text(content).trim().to_string();
        if heading.uppercase {
            text = text.to_uppercase();
        }

        // Every font gets the exact text first, then the text with typographic characters
        // folded to ASCII. Only if no font manages either do we leave characters out.
        let folded = font::fold(&text);
        let attempts = heading
            .fonts
            .iter()
            .flat_map(|f| [(f, text.clone()), (f, folded.clone())])
            .chain(
                heading
                    .fonts
                    .iter()
                    .map(|f| (f, font::drop_missing(f.as_ref(), &folded))),
            );
        for (big_font, text) in attempts {
            if let Some(rows) = font::render_wrapped(big_font.as_ref(), &text, width) {
                let mut out = Vec::new();
                for art in rows {
                    let art_width = art.width();
                    let palette = heading.font_colors.then_some(&self.theme.palette);
                    for line in art_lines(&art, heading.style, palette) {
                        out.push(align(line, art_width, width, heading.align));
                    }
                }
                return out;
            }
        }

        // No font fits: styled text.
        let spans: Vec<Span<'static>> = content
            .iter()
            .map(|i| {
                let text = self.text(&i.text);
                let text = if heading.uppercase { text.to_uppercase() } else { text };
                Span::styled(text, self.inline_style(i.style, heading.style))
            })
            .collect();
        wrap(&spans, width)
            .into_iter()
            .map(|line| {
                let line_width = line.width();
                align(line, line_width, width, heading.align)
            })
            .collect()
    }

    fn code(&self, lang: Option<&str>, text: &str, width: usize) -> Vec<Line<'static>> {
        #[cfg(feature = "mermaid")]
        if lang.is_some_and(|l| l.eq_ignore_ascii_case("mermaid"))
            && let Some(lines) = self.diagram(text, width)
        {
            return lines;
        }
        let style = self.theme.styles.code_block;
        // The theme's padding, less in narrow windows: at least a third stays for the code.
        let side_width = self.theme.code_padding.min(width.saturating_sub(1) / 3);
        let side = " ".repeat(side_width);
        let inner = width.saturating_sub(2 * side_width).max(1);
        let blank = || Line::from(Span::styled(" ".repeat(inner + 2 * side_width), style));
        let mut out = Vec::new();
        if let Some(lang) = lang {
            let lang = self.text(lang);
            let label = pad(take_width(&lang, inner).0, inner);
            out.push(Line::from(Span::styled(
                format!("{side}{label}{side}"),
                style.patch(self.theme.styles.code_lang),
            )));
        }
        out.extend(std::iter::repeat_with(blank).take(self.theme.code_padding_y));
        for raw in self.text(&text.replace('\t', "    ")).split('\n') {
            let mut rest = raw;
            loop {
                let (head, tail) = take_width(rest, inner);
                // A wide character in a very narrow window doesn't fit with padding: leave it out.
                let text = if head.width() > inner {
                    head.to_string()
                } else {
                    format!("{side}{}{side}", pad(head, inner))
                };
                out.push(Line::from(Span::styled(text, style)));
                if tail.is_empty() {
                    break;
                }
                rest = tail;
            }
        }
        out.extend(std::iter::repeat_with(blank).take(self.theme.code_padding_y));
        out
    }

    #[cfg(feature = "mermaid")]
    /// A Mermaid diagram as line art in a code block, or `None` (then the source is shown)
    /// when it cannot be drawn or is wider than the window.
    fn diagram(&self, src: &str, width: usize) -> Option<Vec<Line<'static>>> {
        let art = crate::diagram::mermaid(src, self.theme.ascii)?;
        let art_width = art.iter().map(|l| l.width()).max()?;
        if art_width > width {
            return None;
        }
        let style = self.theme.styles.code_block;
        let side_width = self.theme.code_padding.min((width - art_width) / 2);
        let side = " ".repeat(side_width);
        let inner = width - 2 * side_width;
        let blank = || Line::from(Span::styled(" ".repeat(width), style));
        let mut out: Vec<Line<'static>> = std::iter::repeat_with(blank).take(self.theme.code_padding_y).collect();
        out.extend(
            art.iter()
                .map(|line| Line::from(Span::styled(format!("{side}{}{side}", pad(line, inner)), style))),
        );
        out.extend(std::iter::repeat_with(blank).take(self.theme.code_padding_y));
        Some(out)
    }

    fn list(&self, start: Option<u64>, items: &[ListItem], width: usize, base: Style) -> Vec<Line<'static>> {
        let depth = self.depth.get();
        self.depth.set(depth + 1);
        let symbols = &self.theme.symbols;
        let number_width = start.map_or(0, |s| format!("{}.", s + items.len() as u64 - 1).width());

        let mut out = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let marker = match (item.task, start) {
                (Some(true), _) => symbols.task_done.clone(),
                (Some(false), _) => symbols.task_open.clone(),
                (None, Some(s)) => format!("{:>number_width$}", format!("{}.", s + i as u64)),
                (None, None) => symbols.bullets[depth % symbols.bullets.len()].clone(),
            };
            let marker = format!("{marker} ");
            let marker_width = marker.width();
            // Deep nesting in a narrow window: no room left for marker and text, so the
            // item goes without its indent rather than off the edge.
            if marker_width + 2 > width {
                out.extend(self.blocks(&item.blocks, width, base, true));
                continue;
            }
            let mut lines = self.blocks(&item.blocks, width.saturating_sub(marker_width).max(1), base, true);
            if lines.is_empty() {
                lines.push(Line::default());
            }
            let first = Span::styled(marker, self.theme.styles.bullet);
            let rest = Span::raw(" ".repeat(marker_width));
            out.extend(prefix(lines, &[first], &[rest]));
        }

        self.depth.set(depth);
        out
    }

    fn rule(&self, width: usize) -> Line<'static> {
        let pattern = &self.theme.symbols.rule;
        let count = width / pattern.width().max(1);
        Line::from(Span::styled(pattern.repeat(count), self.theme.styles.rule))
    }
}

/// Turns big text into styled lines. With a palette, the font's own colours are used;
/// without one, everything is drawn in `base`.
pub fn art_lines(art: &Art, base: Style, palette: Option<&[Color; 16]>) -> Vec<Line<'static>> {
    let cell_style = |cell: &ArtCell| -> Style {
        let mut style = base;
        if let Some(palette) = palette {
            if let Some(fg) = cell.fg {
                style = style.fg(palette[usize::from(fg & 0x0F)]);
            }
            if let Some(bg) = cell.bg {
                style = style.bg(palette[usize::from(bg & 0x0F)]);
            }
        }
        style
    };
    art.lines
        .iter()
        .map(|cells| {
            // One span per run of cells with the same style.
            let mut spans: Vec<Span<'static>> = Vec::new();
            let mut run = String::new();
            let mut run_style: Option<Style> = None;
            for cell in cells {
                // A blank cell looks the same in any foreground colour, so it joins the
                // current run, unless that run has a background of its own to spill.
                if cell.ch == ' ' && cell.bg.is_none() && run_style.is_some_and(|s| s.bg == base.bg) {
                    run.push(' ');
                    continue;
                }
                let style = cell_style(cell);
                if run_style.is_some_and(|s| s != style) {
                    spans.push(Span::styled(std::mem::take(&mut run), run_style.unwrap_or(base)));
                }
                run_style = Some(style);
                run.push(cell.ch);
            }
            if !run.is_empty() {
                spans.push(Span::styled(run, run_style.unwrap_or(base)));
            }
            Line::from(spans)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{markdown::parse, theme};
    use ratatui::style::Stylize;

    fn text_of(line: &Line) -> String {
        line.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    fn render_plain(src: &str, width: usize) -> Vec<String> {
        let theme = theme::load(&crate::env::Env::isolated(), "default", false).unwrap();
        render(&parse(src), &theme, width).lines.iter().map(text_of).collect()
    }

    #[test]
    fn wraps_at_width_and_keeps_styles() {
        let spans = vec![
            Span::raw("aaa bbb "),
            Span::styled("ccc", Style::default().bold()),
            Span::raw(" ddd"),
        ];
        let lines = wrap(&spans, 7);
        let texts: Vec<String> = lines.iter().map(text_of).collect();
        assert_eq!(texts, ["aaa bbb", "ccc ddd"]);
        assert!(
            lines[1].spans[0]
                .style
                .add_modifier
                .contains(ratatui::style::Modifier::BOLD)
        );
    }

    #[test]
    fn punctuation_after_styled_word_has_no_space() {
        let lines = render_plain("Hello **world**, again", 80);
        assert_eq!(lines, ["Hello world, again"]);
    }

    #[test]
    fn splits_long_words() {
        let lines = wrap(&[Span::raw("abcdefghij")], 4);
        let texts: Vec<String> = lines.iter().map(text_of).collect();
        assert_eq!(texts, ["abcd", "efgh", "ij"]);
    }

    #[test]
    fn headings_use_big_font_without_hashes() {
        let lines = render_plain("# Hi", 80);
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert!(lines.iter().all(|l| !l.contains('#')));
        assert!(lines.iter().any(|l| l.contains('█')));
    }

    #[test]
    fn heading_falls_back_to_text_when_too_narrow() {
        let lines = render_plain("# Hi", 5);
        assert_eq!(lines, ["Hi"]);
    }

    #[test]
    fn nested_list_markers() {
        let lines = render_plain("- one\n  - two\n- [x] three\n\n1. a\n2. b\n", 40);
        assert_eq!(lines, ["• one", "  ◦ two", "☑ three", "", "1. a", "2. b"]);
    }

    #[test]
    fn quote_and_rule() {
        let lines = render_plain("> said\n\n---\n", 10);
        assert_eq!(lines, ["▌ said", "", "──────────"]);
    }

    #[test]
    fn table_fits_width() {
        let lines = render_plain(
            "| name | value |\n|---|--:|\n| a | 1 |\n| a very long name | 22 |\n",
            20,
        );
        assert!(lines.iter().all(|l| l.width() <= 20), "{lines:#?}");
        assert!(lines[0].starts_with('╭'));
        assert!(lines.iter().any(|l| l.contains('…')));
    }

    #[test]
    fn space_around_headings() {
        let mut theme = theme::load(&crate::env::Env::isolated(), "classic", false).unwrap();
        theme.headings[0].fonts.clear();
        theme.headings[1].fonts.clear();
        let text = |theme: &Theme| -> Vec<String> {
            render(&parse("intro\n\n# One\n\n## Two\n\ntext\n"), theme, 40)
                .lines
                .iter()
                .map(text_of)
                .collect()
        };
        assert_eq!(text(&theme), ["intro", "", "", "One", "", "", "Two", "", "", "text"]);
        theme.headings[0].space_before = 3;
        theme.headings[1].space_after = 0;
        let lines = text(&theme);
        assert_eq!(
            lines,
            ["intro", "", "", "", "", "One", "", "", "Two", "", "text"],
            "max, not sum"
        );
        let r = render(&parse("intro\n\n# One\n"), &theme, 40);
        assert_eq!(r.headings, [5], "jumps land on the heading, not the space");
    }

    #[test]
    fn narrow_table_is_stacked() {
        let lines = render_plain("| Name | Size |\n|---|---|\n| a.md | 3 |\n| b.md | 12 |\n", 8);
        assert_eq!(lines, ["Name:", "a.md", "Size: 3", "", "Name:", "b.md", "Size: 12"]);
    }

    #[cfg(feature = "mermaid")]
    #[test]
    fn mermaid_blocks_become_diagrams() {
        let src = "```mermaid\ngraph LR\n  A-->B\n```\n";
        let lines = render_plain(src, 20);
        assert_eq!(
            lines,
            [
                "                    ",
                "  ┌───┐    ┌───┐    ",
                "  │ A │───►│ B │    ",
                "  └───┘    └───┘    ",
                "                    ",
            ]
        );
        // Too narrow for the diagram: the source, as a code block.
        let narrow = render_plain(src, 10);
        assert!(narrow.iter().any(|l| l.contains("A-->")), "{narrow:?}");
        // A diagram mmdflux cannot draw: the source too.
        let pie = render_plain("```mermaid\npie\n  \"a\" : 1\n```\n", 30);
        assert!(
            pie.iter().any(|l| l.contains("mermaid")) && pie.iter().any(|l| l.contains("pie")),
            "{pie:?}"
        );
        // Other languages are untouched.
        let sh = render_plain("```sh\ngraph LR\n```\n", 30);
        assert!(sh.iter().any(|l| l.contains("graph LR")), "{sh:?}");
    }

    #[test]
    fn code_block_is_padded_to_width() {
        let lines = render_plain("```sh\nls -la\n```\n", 12);
        assert_eq!(lines, ["  sh        ", "            ", "  ls -la    ", "            "]);
        // Narrow: the padding shrinks so the code keeps most of the room.
        assert_eq!(
            render_plain("```\nabcdef\n```\n", 4),
            ["", " ab ", " cd ", " ef ", ""].map(|l| if l.is_empty() { "    " } else { l })
        );
    }

    #[test]
    fn background_does_not_spill_into_blank_cells() {
        let palette: [Color; 16] = std::array::from_fn(|i| Color::Indexed(u8::try_from(i).unwrap()));
        let green = ArtCell {
            ch: '$',
            fg: Some(10),
            bg: Some(2),
        };
        let art = Art {
            lines: vec![vec![green, ArtCell::BLANK, ArtCell::BLANK, ArtCell::plain('x')]],
        };
        let line = art_lines(&art, Style::default(), Some(&palette)).pop().unwrap();
        let spans: Vec<(&str, Option<Color>)> = line.spans.iter().map(|s| (s.content.as_ref(), s.style.bg)).collect();
        assert_eq!(spans, [("$", Some(Color::Indexed(2))), ("  x", None)]);
    }
}
