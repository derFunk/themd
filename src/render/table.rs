//! Tables: column widths that fit the window, cell alignment and borders.

use ratatui::{
    style::Style,
    text::{Line, Span},
};

use super::{
    Renderer,
    text::{spans_width, truncate, wrap},
};
use crate::markdown::{Align, Inline};

impl Renderer<'_> {
    pub(super) fn table(
        &self,
        aligns: &[Align],
        header: &[Vec<Inline>],
        rows: &[Vec<Vec<Inline>>],
        width: usize,
        base: Style,
    ) -> Vec<Line<'static>> {
        let columns = header.len().max(rows.iter().map(Vec::len).max().unwrap_or(0));
        if columns == 0 {
            return Vec::new();
        }
        let cell = |content: Option<&Vec<Inline>>, style: Style| -> Vec<Span<'static>> {
            content
                .map(|inlines| {
                    inlines
                        .iter()
                        .map(|i| {
                            let text = if i.is_break() {
                                " ".to_string()
                            } else {
                                self.text(&i.text)
                            };
                            Span::styled(text, self.inline_style(i.style, style))
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let header_style = base.patch(self.theme.styles.table_header);
        let head: Vec<Vec<Span<'static>>> = (0..columns).map(|c| cell(header.get(c), header_style)).collect();
        let body: Vec<Vec<Vec<Span<'static>>>> = rows
            .iter()
            .map(|row| (0..columns).map(|c| cell(row.get(c), base)).collect())
            .collect();

        // Too narrow for a border around every column: one "header: value" line per cell.
        if width < 4 * columns + 1 {
            return stacked(&head, &body, width, header_style);
        }

        // Natural column widths, then shrink the widest column until the table fits.
        let mut widths: Vec<usize> = (0..columns)
            .map(|c| {
                std::iter::once(&head[c])
                    .chain(body.iter().map(|r| &r[c]))
                    .map(|s| spans_width(s))
                    .max()
                    .unwrap_or(0)
                    .max(1)
            })
            .collect();
        let available = width.saturating_sub(3 * columns + 1).max(columns);
        while widths.iter().sum::<usize>() > available {
            let (widest, &w) = widths.iter().enumerate().max_by_key(|(_, w)| **w).unwrap();
            if w <= 1 {
                break;
            }
            widths[widest] -= 1;
        }

        let border = &self.theme.symbols.border;
        let border_style = self.theme.styles.table_border;
        let ellipsis = &self.theme.symbols.ellipsis;
        let separator = |left: char, middle: char, right: char| -> Line<'static> {
            let mut s = String::from(left);
            for (i, w) in widths.iter().enumerate() {
                if i > 0 {
                    s.push(middle);
                }
                s.extend(std::iter::repeat_n(border.horizontal, w + 2));
            }
            s.push(right);
            Line::from(Span::styled(s, border_style))
        };
        let row_line = |cells: &[Vec<Span<'static>>]| -> Line<'static> {
            let bar = Span::styled(border.vertical.to_string(), border_style);
            let mut spans = vec![bar.clone()];
            for (c, &w) in widths.iter().enumerate() {
                let content = truncate(&cells[c], w, ellipsis);
                let free = w - spans_width(&content).min(w);
                let (left, right) = match aligns.get(c).copied().unwrap_or(Align::Left) {
                    Align::Left => (0, free),
                    Align::Right => (free, 0),
                    Align::Center => (free / 2, free - free / 2),
                };
                spans.push(Span::raw(" ".repeat(left + 1)));
                spans.extend(content);
                spans.push(Span::raw(" ".repeat(right + 1)));
                spans.push(bar.clone());
            }
            Line::from(spans)
        };

        let mut out = vec![
            separator(border.top_left, border.top_t, border.top_right),
            row_line(&head),
            separator(border.left_t, border.cross, border.right_t),
        ];
        out.extend(body.iter().map(|row| row_line(row)));
        out.push(separator(border.bottom_left, border.bottom_t, border.bottom_right));
        out
    }
}

/// A table for a narrow window: each row as "header: value" lines, rows apart by a blank line.
fn stacked(
    head: &[Vec<Span<'static>>],
    body: &[Vec<Vec<Span<'static>>>],
    width: usize,
    header_style: Style,
) -> Vec<Line<'static>> {
    if body.is_empty() {
        return head.iter().flat_map(|h| wrap(h, width)).collect();
    }
    let mut out = Vec::new();
    for (r, row) in body.iter().enumerate() {
        if r > 0 {
            out.push(Line::default());
        }
        for (label, value) in head.iter().zip(row) {
            let mut spans = label.clone();
            if !label.is_empty() {
                spans.push(Span::styled(": ", header_style));
            }
            spans.extend(value.iter().cloned());
            out.extend(wrap(&spans, width));
        }
    }
    out
}
