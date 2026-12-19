//! Width-aware text helpers: wrapping styled spans, padding, cutting and aligning.

use ratatui::{
    style::Style,
    text::{Line, Span},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::theme::HAlign;

/// Puts `first` in front of the first line and `rest` in front of all others.
pub(super) fn prefix(lines: Vec<Line<'static>>, first: &[Span<'static>], rest: &[Span<'static>]) -> Vec<Line<'static>> {
    lines
        .into_iter()
        .enumerate()
        .map(|(i, line)| {
            let mut spans = if i == 0 { first.to_vec() } else { rest.to_vec() };
            spans.extend(line.spans);
            Line::from(spans)
        })
        .collect()
}

/// Indents a line so a block of `block_width` columns sits left, centred or right.
pub(super) fn align(line: Line<'static>, block_width: usize, width: usize, align: HAlign) -> Line<'static> {
    let free = width.saturating_sub(block_width);
    let indent = match align {
        HAlign::Left => 0,
        HAlign::Center => free / 2,
        HAlign::Right => free,
    };
    if indent == 0 {
        return line;
    }
    let mut spans = vec![Span::raw(" ".repeat(indent))];
    spans.extend(line.spans);
    Line::from(spans)
}

pub(super) fn spans_width(spans: &[Span]) -> usize {
    spans.iter().map(|s| s.content.width()).sum()
}

pub(super) fn pad(s: &str, width: usize) -> String {
    format!("{s}{}", " ".repeat(width.saturating_sub(s.width())))
}

/// Splits off the longest start of `s` that fits in `width` columns. Takes at least one
/// character, so callers always make progress.
pub(super) fn take_width(s: &str, width: usize) -> (&str, &str) {
    let mut used = 0;
    for (i, c) in s.char_indices() {
        let w = c.width().unwrap_or(0);
        if used + w > width && i > 0 {
            return s.split_at(i);
        }
        used += w;
    }
    (s, "")
}

/// Cuts spans to `max` columns, ending with `ellipsis` when something was cut.
pub(super) fn truncate(spans: &[Span<'static>], max: usize, ellipsis: &str) -> Vec<Span<'static>> {
    if spans_width(spans) <= max {
        return spans.to_vec();
    }
    let limit = max.saturating_sub(ellipsis.width());
    let mut out = Vec::new();
    let mut used = 0;
    let mut style = Style::default();
    for span in spans {
        style = span.style;
        let mut taken = String::new();
        for c in span.content.chars() {
            let w = c.width().unwrap_or(0);
            if used + w > limit {
                break;
            }
            used += w;
            taken.push(c);
        }
        let complete = taken.len() == span.content.len();
        if !taken.is_empty() {
            out.push(Span::styled(taken, span.style));
        }
        if !complete {
            break;
        }
    }
    out.push(Span::styled(ellipsis.to_string(), style));
    out
}

/// Word-wraps styled text. Spans with the text "\n" force a line break.
pub fn wrap(spans: &[Span<'static>], width: usize) -> Vec<Line<'static>> {
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut current: Vec<Span<'static>> = Vec::new();
    let mut current_width = 0;
    // Style of the whitespace waiting to be written before the next word.
    let mut space: Option<Style> = None;

    for span in spans {
        if span.content == "\n" {
            lines.push(Line::from(std::mem::take(&mut current)));
            current_width = 0;
            space = None;
            continue;
        }
        for (is_space, piece) in pieces(&span.content) {
            if is_space {
                if current_width > 0 {
                    space = Some(span.style);
                }
                continue;
            }
            let space_width = usize::from(space.is_some());
            if current_width > 0 && current_width + space_width + piece.width() > width {
                lines.push(Line::from(std::mem::take(&mut current)));
                current_width = 0;
            } else if let Some(style) = space {
                current.push(Span::styled(" ", style));
                current_width += 1;
            }
            space = None;

            // Words longer than a line are split.
            let mut rest = piece;
            while current_width + rest.width() > width {
                if current_width > 0 {
                    lines.push(Line::from(std::mem::take(&mut current)));
                    current_width = 0;
                    continue;
                }
                let (head, tail) = take_width(rest, width);
                current.push(Span::styled(head.to_string(), span.style));
                lines.push(Line::from(std::mem::take(&mut current)));
                rest = tail;
            }
            if !rest.is_empty() {
                current_width += rest.width();
                current.push(Span::styled(rest.to_string(), span.style));
            }
        }
    }
    if !current.is_empty() {
        lines.push(Line::from(current));
    }
    lines
}

/// Splits text into runs of whitespace and non-whitespace.
pub(super) fn pieces(s: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut kind: Option<bool> = None;
    for (i, c) in s.char_indices() {
        let is_space = c.is_whitespace();
        if let Some(previous) = kind {
            if previous != is_space {
                out.push((previous, &s[start..i]));
                start = i;
            }
        }
        kind = Some(is_space);
    }
    if let Some(previous) = kind {
        out.push((previous, &s[start..]));
    }
    out
}
