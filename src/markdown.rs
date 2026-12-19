//! Markdown parsing into a small document model that the renderer can lay out.

use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag};

/// Inline formatting that applies to a piece of text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InlineStyle {
    pub strong: bool,
    pub emphasis: bool,
    pub strike: bool,
    pub code: bool,
    pub link: bool,
}

/// A piece of text with one style. A hard line break is the text "\n".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inline {
    pub text: String,
    pub style: InlineStyle,
}

impl Inline {
    pub fn is_break(&self) -> bool {
        self.text == "\n"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Heading {
        level: u8,
        content: Vec<Inline>,
    },
    Paragraph(Vec<Inline>),
    Code {
        lang: Option<String>,
        text: String,
    },
    Quote(Vec<Block>),
    List {
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Rule,
    Table {
        aligns: Vec<Align>,
        header: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItem {
    /// `Some(done)` for task list items (`- [x]`).
    pub task: Option<bool>,
    pub blocks: Vec<Block>,
}

/// The text of some inlines without formatting, line breaks as spaces.
pub fn plain_text(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|i| if i.is_break() { " " } else { i.text.as_str() })
        .collect()
}

pub fn parse(src: &str) -> Vec<Block> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut builder = Builder::new();
    for event in Parser::new_ext(src, options) {
        builder.event(event);
    }
    builder.finish()
}

enum ContainerKind {
    Root,
    Quote,
    Item,
}

enum InlineKind {
    Paragraph,
    Heading(u8),
    Cell,
}

/// One open element while walking the event stream. Every `Start` event pushes exactly one
/// frame and every `End` event pops one, so the exact shape of `TagEnd` never matters.
enum Frame {
    /// Holds blocks. `pending` collects text of tight list items, which has no paragraph.
    Container {
        kind: ContainerKind,
        blocks: Vec<Block>,
        pending: Vec<Inline>,
        task: Option<bool>,
    },
    List {
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Inlines {
        kind: InlineKind,
        content: Vec<Inline>,
    },
    Code {
        lang: Option<String>,
        text: String,
    },
    Table {
        aligns: Vec<Align>,
        header: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    Row {
        head: bool,
        cells: Vec<Vec<Inline>>,
    },
    /// Emphasis, strong, strikethrough or link: changes the style of the text inside.
    Style,
    Image,
    /// Raw HTML or metadata: its content is dropped.
    Skip,
    /// Anything else (footnotes, …): its text passes through to the parent.
    Transparent,
}

fn container(kind: ContainerKind) -> Frame {
    Frame::Container {
        kind,
        blocks: Vec::new(),
        pending: Vec::new(),
        task: None,
    }
}

struct Builder {
    stack: Vec<Frame>,
    styles: Vec<InlineStyle>,
}

impl Builder {
    fn new() -> Self {
        Self {
            stack: vec![container(ContainerKind::Root)],
            styles: Vec::new(),
        }
    }

    fn style(&self) -> InlineStyle {
        self.styles.last().copied().unwrap_or_default()
    }

    fn push_style(&mut self, change: impl FnOnce(&mut InlineStyle)) {
        let mut style = self.style();
        change(&mut style);
        self.styles.push(style);
        self.stack.push(Frame::Style);
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(_) => self.end(),
            Event::Text(text) => {
                if let Some(Frame::Code { text: code, .. }) = self.stack.last_mut() {
                    code.push_str(&text);
                } else {
                    let style = self.style();
                    self.text(text.to_string(), style);
                }
            }
            Event::Code(text) => {
                let style = InlineStyle {
                    code: true,
                    ..self.style()
                };
                self.text(text.to_string(), style);
            }
            Event::SoftBreak => {
                let style = self.style();
                self.text(" ".into(), style);
            }
            Event::HardBreak => {
                let style = self.style();
                self.text("\n".into(), style);
            }
            Event::Rule => self.block(Block::Rule),
            Event::TaskListMarker(done) => {
                for frame in self.stack.iter_mut().rev() {
                    if let Frame::Container {
                        kind: ContainerKind::Item,
                        task,
                        ..
                    } = frame
                    {
                        *task = Some(done);
                        break;
                    }
                }
            }
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag) {
        let frame = match tag {
            Tag::Paragraph => Frame::Inlines {
                kind: InlineKind::Paragraph,
                content: Vec::new(),
            },
            Tag::Heading { level, .. } => Frame::Inlines {
                kind: InlineKind::Heading(heading_level(level)),
                content: Vec::new(),
            },
            Tag::BlockQuote(..) => container(ContainerKind::Quote),
            Tag::CodeBlock(kind) => {
                let lang = match kind {
                    CodeBlockKind::Fenced(info) => info.split_whitespace().next().map(str::to_string),
                    CodeBlockKind::Indented => None,
                };
                Frame::Code {
                    lang,
                    text: String::new(),
                }
            }
            Tag::List(start) => Frame::List {
                start,
                items: Vec::new(),
            },
            Tag::Item => container(ContainerKind::Item),
            Tag::Table(aligns) => Frame::Table {
                aligns: aligns
                    .iter()
                    .map(|a| match a {
                        Alignment::Center => Align::Center,
                        Alignment::Right => Align::Right,
                        _ => Align::Left,
                    })
                    .collect(),
                header: Vec::new(),
                rows: Vec::new(),
            },
            Tag::TableHead => Frame::Row {
                head: true,
                cells: Vec::new(),
            },
            Tag::TableRow => Frame::Row {
                head: false,
                cells: Vec::new(),
            },
            Tag::TableCell => Frame::Inlines {
                kind: InlineKind::Cell,
                content: Vec::new(),
            },
            Tag::Emphasis => return self.push_style(|s| s.emphasis = true),
            Tag::Strong => return self.push_style(|s| s.strong = true),
            Tag::Strikethrough => return self.push_style(|s| s.strike = true),
            Tag::Link { .. } => return self.push_style(|s| s.link = true),
            Tag::Image { .. } => {
                let style = InlineStyle {
                    emphasis: true,
                    ..self.style()
                };
                self.text("[image: ".into(), style);
                self.styles.push(style);
                Frame::Image
            }
            Tag::HtmlBlock | Tag::MetadataBlock(_) => Frame::Skip,
            _ => Frame::Transparent,
        };
        self.stack.push(frame);
    }

    fn end(&mut self) {
        let Some(frame) = self.stack.pop() else { return };
        match frame {
            root @ Frame::Container {
                kind: ContainerKind::Root,
                ..
            } => self.stack.push(root),
            Frame::Container {
                kind: ContainerKind::Quote,
                mut blocks,
                pending,
                ..
            } => {
                flush(&mut blocks, pending);
                self.block(Block::Quote(blocks));
            }
            Frame::Container {
                kind: ContainerKind::Item,
                mut blocks,
                pending,
                task,
            } => {
                flush(&mut blocks, pending);
                if let Some(Frame::List { items, .. }) = self.stack.last_mut() {
                    items.push(ListItem { task, blocks });
                }
            }
            Frame::List { start, items } => self.block(Block::List { start, items }),
            Frame::Inlines { kind, content } => match kind {
                InlineKind::Paragraph => {
                    if !content.is_empty() {
                        self.block(Block::Paragraph(content));
                    }
                }
                InlineKind::Heading(level) => self.block(Block::Heading { level, content }),
                InlineKind::Cell => {
                    if let Some(Frame::Row { cells, .. }) = self.stack.last_mut() {
                        cells.push(content);
                    }
                }
            },
            Frame::Code { lang, text } => self.block(Block::Code {
                lang,
                text: text.trim_end_matches('\n').to_string(),
            }),
            Frame::Table { aligns, header, rows } => self.block(Block::Table { aligns, header, rows }),
            Frame::Row { head, cells } => {
                if let Some(Frame::Table { header, rows, .. }) = self.stack.last_mut() {
                    if head {
                        *header = cells;
                    } else {
                        rows.push(cells);
                    }
                }
            }
            Frame::Style => {
                self.styles.pop();
            }
            Frame::Image => {
                let style = self.style();
                self.styles.pop();
                self.text("]".into(), style);
            }
            Frame::Skip | Frame::Transparent => {}
        }
    }

    /// Adds text to the nearest element that holds inline content.
    fn text(&mut self, text: String, style: InlineStyle) {
        let inline = Inline { text, style };
        for frame in self.stack.iter_mut().rev() {
            match frame {
                Frame::Inlines { content, .. } => {
                    content.push(inline);
                    return;
                }
                Frame::Container { pending, .. } => {
                    pending.push(inline);
                    return;
                }
                Frame::Style | Frame::Image | Frame::Transparent => {}
                _ => return,
            }
        }
    }

    /// Adds a finished block to the nearest container.
    fn block(&mut self, block: Block) {
        for frame in self.stack.iter_mut().rev() {
            if let Frame::Container { blocks, pending, .. } = frame {
                flush(blocks, std::mem::take(pending));
                blocks.push(block);
                return;
            }
        }
    }

    fn finish(mut self) -> Vec<Block> {
        while self.stack.len() > 1 {
            self.end();
        }
        match self.stack.pop() {
            Some(Frame::Container {
                mut blocks, pending, ..
            }) => {
                flush(&mut blocks, pending);
                blocks
            }
            _ => Vec::new(),
        }
    }
}

/// Turns loose text (from tight list items) into a paragraph.
fn flush(blocks: &mut Vec<Block>, pending: Vec<Inline>) {
    if pending.iter().any(|i| !i.text.trim().is_empty()) {
        blocks.push(Block::Paragraph(pending));
    }
}

fn heading_level(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str) -> Inline {
        Inline {
            text: t.into(),
            style: InlineStyle::default(),
        }
    }

    #[test]
    fn heading_without_hashes() {
        let doc = parse("## Hello *world*\n");
        let Block::Heading { level, content } = &doc[0] else {
            panic!("{doc:?}")
        };
        assert_eq!(*level, 2);
        assert_eq!(plain_text(content), "Hello world");
        assert!(content[1].style.emphasis);
    }

    #[test]
    fn tight_list_with_nested_list_and_tasks() {
        let doc = parse("- one\n  - inner\n- [x] done\n");
        let Block::List { start: None, items } = &doc[0] else {
            panic!("{doc:?}")
        };
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].blocks[0], Block::Paragraph(vec![text("one")]));
        assert!(matches!(items[0].blocks[1], Block::List { .. }));
        assert_eq!(items[1].task, Some(true));
    }

    #[test]
    fn table_with_alignment() {
        let doc = parse("| a | b |\n|:--|--:|\n| 1 | 2 |\n");
        let Block::Table { aligns, header, rows } = &doc[0] else {
            panic!("{doc:?}")
        };
        assert_eq!(aligns, &[Align::Left, Align::Right]);
        assert_eq!(plain_text(&header[1]), "b");
        assert_eq!(plain_text(&rows[0][0]), "1");
    }

    #[test]
    fn code_block_and_quote() {
        let doc = parse("> quoted **text**\n\n```rust\nfn main() {}\n```\n");
        assert!(matches!(&doc[0], Block::Quote(inner) if inner.len() == 1));
        assert_eq!(
            doc[1],
            Block::Code {
                lang: Some("rust".into()),
                text: "fn main() {}".into()
            }
        );
    }

    #[test]
    fn html_is_dropped() {
        let doc = parse("<div>\nhidden\n</div>\n\nshown\n");
        assert_eq!(doc, vec![Block::Paragraph(vec![text("shown")])]);
    }
}
