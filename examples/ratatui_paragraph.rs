//! Shows a themed Markdown document inside your own ratatui app, in a scrollable
//! `Paragraph`. Keys: up/down or j/k to scroll, q to quit.
//!
//! `cargo run --example ratatui_paragraph`

use themd::ratatui::{
    self,
    crossterm::event::{self, Event, KeyCode, KeyEventKind},
    layout::{Constraint, Layout},
    text::Text,
    widgets::{Block, Borders, Paragraph},
};

const DOC: &str = "# themd in a TUI\n\n\
This pane is a plain ratatui `Paragraph`. The lines come from \
`themd::Renderer::render_lines`.\n\n\
## Lists\n\n- one\n- two\n- three\n\n\
## Code\n\n```rust\nlet lines = renderer.render_lines(markdown);\n```\n";

fn main() -> std::io::Result<()> {
    let mut renderer = themd::Renderer::builder()
        .theme("space")
        .frame(false)
        .build()
        .map_err(std::io::Error::other)?;
    let doc = themd::markdown::parse(DOC);

    let mut terminal = ratatui::init();
    let mut scroll: u16 = 0;
    let result = loop {
        let drawn = terminal.draw(|frame| {
            let [main, help] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(frame.area());
            // Lay out for the space inside the border; this also follows resizes.
            renderer.set_width(usize::from(main.width.saturating_sub(2)));
            let lines = renderer.render_blocks(&doc);
            let view = Paragraph::new(Text::from(lines))
                .block(Block::default().borders(Borders::ALL).title(" README "))
                .scroll((scroll, 0));
            frame.render_widget(view, main);
            frame.render_widget("up/down to scroll, q to quit", help);
        });
        if let Err(e) = drawn {
            break Err(e);
        }
        match event::read() {
            Ok(Event::Key(key)) if key.kind == KeyEventKind::Press => match key.code {
                KeyCode::Char('q') | KeyCode::Esc => break Ok(()),
                KeyCode::Down | KeyCode::Char('j') => scroll = scroll.saturating_add(1),
                KeyCode::Up | KeyCode::Char('k') => scroll = scroll.saturating_sub(1),
                _ => {}
            },
            Ok(_) => {}
            Err(e) => break Err(e),
        }
    };
    ratatui::restore();
    result
}
