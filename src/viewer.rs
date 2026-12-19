//! The interactive full-screen viewer.

use std::{fs, path::PathBuf};

use anyhow::Result;
use ratatui::{
    DefaultTerminal, Frame,
    crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use unicode_width::UnicodeWidthStr;

use crate::{
    markdown::{self, Block},
    render::{self, Rendered},
    theme::Theme,
};

/// What the event loop does after a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Quit,
}

pub struct App {
    title: String,
    /// The file to reload with `r`; `None` for stdin.
    path: Option<PathBuf>,
    doc: Vec<Block>,
    theme: Theme,
    color: bool,
    /// Draw the theme's frame (if it fits); F switches it.
    framed: bool,
    rendered: Rendered,
    /// Room `rendered` was laid out for, and whether with a frame; width 0 means it needs a
    /// new layout.
    rendered_for: (usize, bool),
    /// Total width of `rendered`, frame included.
    rendered_width: usize,
    scroll: usize,
    view_height: usize,
    message: Option<String>,
}

impl App {
    /// A viewer for `doc`. `path` is where `r` reloads from; `None` for stdin.
    pub fn new(title: String, path: Option<PathBuf>, doc: Vec<Block>, theme: Theme, color: bool, framed: bool) -> Self {
        Self {
            title,
            path,
            doc,
            theme,
            color,
            framed,
            rendered: Rendered {
                lines: Vec::new(),
                headings: Vec::new(),
            },
            rendered_for: (0, false),
            rendered_width: 0,
            scroll: 0,
            view_height: 0,
            message: None,
        }
    }

    pub fn run(mut self) -> Result<()> {
        let mut terminal = ratatui::init();
        let result = self.event_loop(&mut terminal);
        ratatui::restore();
        result
    }

    fn event_loop(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        loop {
            terminal.draw(|frame| self.draw(frame))?;
            // Resize events need no handling: the next draw lays the text out again.
            if let Event::Key(key) = event::read()? {
                if self.handle_key(key) == Flow::Quit {
                    return Ok(());
                }
            }
        }
    }

    /// Acts on one key. Kept apart from the terminal so tests can drive the viewer.
    pub fn handle_key(&mut self, key: KeyEvent) -> Flow {
        if key.kind != KeyEventKind::Press {
            return Flow::Continue;
        }
        self.message = None;
        let page = isize::try_from(self.view_height.max(1)).unwrap_or(isize::MAX);
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return Flow::Quit,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Flow::Quit,
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Enter => self.scroll_by(1),
            KeyCode::Up | KeyCode::Char('k') => self.scroll_by(-1),
            KeyCode::PageDown | KeyCode::Char(' ' | 'f') => self.scroll_by(page),
            KeyCode::PageUp | KeyCode::Char('b') => self.scroll_by(-page),
            KeyCode::Char('d') => self.scroll_by(page / 2),
            KeyCode::Char('u') => self.scroll_by(-page / 2),
            KeyCode::Home | KeyCode::Char('g') => self.scroll = 0,
            KeyCode::End | KeyCode::Char('G') => self.scroll = usize::MAX,
            KeyCode::Tab | KeyCode::Char('n') => self.next_heading(),
            KeyCode::BackTab | KeyCode::Char('N' | 'p') => self.previous_heading(),
            KeyCode::Char('r') => self.reload(),
            KeyCode::Char('F') => self.toggle_frame(),
            _ => {}
        }
        Flow::Continue
    }

    fn scroll_by(&mut self, delta: isize) {
        self.scroll = self.scroll.saturating_add_signed(delta);
    }

    fn next_heading(&mut self) {
        if let Some(&line) = self.rendered.headings.iter().find(|&&l| l > self.scroll) {
            self.scroll = line;
        }
    }

    fn previous_heading(&mut self) {
        if let Some(&line) = self.rendered.headings.iter().rev().find(|&&l| l < self.scroll) {
            self.scroll = line;
        }
    }

    fn toggle_frame(&mut self) {
        if self.theme.frames.is_empty() {
            self.message = Some("this theme has no frame".into());
            return;
        }
        self.framed = !self.framed;
        let available = self.rendered_for.0;
        let fitting = self.theme.frames.iter().find(|f| f.fits(available));
        self.message = Some(match (self.framed, fitting) {
            (true, Some(frame)) => format!("frame on ({})", frame.name),
            (true, None) => "frame on, but the window is too narrow for it".into(),
            (false, _) => "frame off".into(),
        });
    }

    fn reload(&mut self) {
        let Some(path) = &self.path else {
            self.message = Some("stdin can't be reloaded".into());
            return;
        };
        match fs::read_to_string(path) {
            Ok(src) => {
                self.doc = markdown::parse(&src);
                self.rendered_for = (0, false);
                self.message = Some("reloaded".into());
            }
            Err(e) => self.message = Some(format!("reload failed: {e}")),
        }
    }

    fn layout(&mut self, available: usize) {
        if (available, self.framed) != self.rendered_for {
            let max_width = usize::from(self.theme.max_width);
            let (rendered, width) = render::render_page(&self.doc, &self.theme, available, max_width, self.framed);
            self.rendered = rendered;
            if !self.color {
                render::strip_colors(&mut self.rendered.lines);
            }
            self.rendered_for = (available, self.framed);
            self.rendered_width = width;
        }
    }

    /// Draws the visible part of the document and the status bar.
    pub fn draw(&mut self, frame: &mut Frame) {
        let area = frame.area();
        if area.height < 2 || area.width < 4 {
            return;
        }
        let body_height = area.height - 1;

        // Room: the terminal minus margins. The text (plus frame) is centred in it.
        let margin = self.theme.margin.min(area.width / 4);
        let available = area.width.saturating_sub(2 * margin).max(1);
        self.layout(usize::from(available));
        let width = u16::try_from(self.rendered_width).unwrap_or(available).min(area.width);

        self.view_height = usize::from(body_height);
        let total = self.rendered.lines.len();
        let max_scroll = total.saturating_sub(self.view_height);
        self.scroll = self.scroll.min(max_scroll);
        let end = (self.scroll + self.view_height).min(total);
        let visible = self.rendered.lines[self.scroll..end].to_vec();
        let body = Rect {
            x: area.x + (area.width - width) / 2,
            y: area.y,
            width,
            height: body_height,
        };
        frame.render_widget(Paragraph::new(visible), body);

        let status = Rect {
            y: area.y + body_height,
            height: 1,
            ..area
        };
        frame.render_widget(Paragraph::new(self.status_line(total, max_scroll, area.width)), status);
    }

    fn status_line(&self, total: usize, max_scroll: usize, width: u16) -> Line<'static> {
        let mut style = self.theme.styles.status_bar;
        if !self.color {
            style = Style::new().add_modifier(Modifier::REVERSED);
        }
        let percent = (self.scroll * 100).checked_div(max_scroll).unwrap_or(100);
        let position = format!("{}/{}  {percent:>3}%", (self.scroll + 1).min(total.max(1)), total);
        let text = status_text(&StatusParts {
            title: &self.title,
            theme: &self.theme.name,
            position: &position,
            percent: &format!("{percent}%"),
            message: self.message.as_deref(),
            frame_key: !self.theme.frames.is_empty(),
            ascii: self.theme.ascii,
            width: usize::from(width),
        });
        Line::from(Span::styled(text, style))
    }
}

struct StatusParts<'a> {
    title: &'a str,
    theme: &'a str,
    position: &'a str,
    percent: &'a str,
    message: Option<&'a str>,
    frame_key: bool,
    ascii: bool,
    width: usize,
}

/// The status bar text for `width` columns: the fullest version that fits. The key help
/// shrinks first, then the position, then the left side.
fn status_text(p: &StatusParts) -> String {
    let (sep, bar, scroll) = if p.ascii {
        ("  ", "|", "arrows/space")
    } else {
        (" · ", "│", "↑↓/space")
    };
    let scroll = format!("{scroll} scroll");
    let frame = p.frame_key.then_some("F frame");
    let key_sets: [Vec<Option<&str>>; 4] = [
        vec![
            Some("q quit"),
            Some(&scroll),
            Some("n/N heading"),
            frame,
            Some("r reload"),
        ],
        vec![Some("q quit"), Some("n/N heading"), frame, Some("r reload")],
        vec![Some("q quit"), frame],
        vec![Some("q quit")],
    ];
    let mut keys: Vec<String> = key_sets
        .iter()
        .map(|set| set.iter().flatten().copied().collect::<Vec<_>>().join(sep))
        .collect();
    keys.push(String::new());

    let lefts = [
        format!(" themd {bar} {} {bar} {}", p.title, p.theme),
        format!(" {} {bar} {}", p.title, p.theme),
        format!(" {}", p.title),
    ];
    let rights: Vec<String> = if let Some(message) = p.message {
        vec![format!("{message} ")]
    } else {
        let mut rights = Vec::new();
        for position in [p.position, p.percent] {
            for keys in &keys {
                rights.push(if keys.is_empty() {
                    format!("{position} ")
                } else {
                    format!("{position}  {keys} ")
                });
            }
        }
        rights
    };

    let fits = |left: &str, right: &str| left.width() + 1 + right.width() <= p.width;
    let (left, right) = lefts
        .iter()
        .flat_map(|l| rights.iter().map(move |r| (l, r)))
        .find(|(l, r)| fits(l, r))
        .unwrap_or((&lefts[2], &rights[rights.len() - 1]));
    let gap = p.width.saturating_sub(left.width() + right.width()).max(1);
    let mut text = format!("{left}{}{right}", " ".repeat(gap));
    // Still too long (a very long file name): cut it.
    if text.width() > p.width {
        text = text
            .chars()
            .scan(0, |w, c| {
                *w += unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
                (*w <= p.width).then_some(c)
            })
            .collect();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{env::Env, theme};
    use ratatui::{Terminal, backend::TestBackend};
    use std::fmt::Write as _;

    fn new_app(src: &str, theme_name: &str) -> App {
        let theme = theme::load(&Env::isolated(), theme_name, false).unwrap();
        App::new("doc.md".into(), None, markdown::parse(src), theme, false, true)
    }

    fn press(app: &mut App, code: KeyCode) -> Flow {
        app.handle_key(KeyEvent::from(code))
    }

    /// Draws into an in-memory terminal and returns the screen as text, one row per line.
    fn screen(app: &mut App, width: u16, height: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let buffer = terminal.backend().buffer();
        (0..height)
            .map(|y| (0..width).map(|x| buffer[(x, y)].symbol()).collect::<String>())
            .collect()
    }

    fn long_doc() -> String {
        (1..=60).fold(String::new(), |mut doc, i| {
            let _ = write!(doc, "Paragraph number {i}.\n\n");
            doc
        })
    }

    #[test]
    fn scrolls_pages_and_ends() {
        let mut app = new_app(&long_doc(), "default");
        let first = screen(&mut app, 60, 12);
        assert!(first[0].contains("Paragraph number 1."), "{first:?}");
        assert!(
            first[11].contains("doc.md") && first[11].contains("default"),
            "status bar: {:?}",
            first[11]
        );

        press(&mut app, KeyCode::Char(' '));
        let second = screen(&mut app, 60, 12);
        assert_ne!(first[..11], second[..11], "space scrolls a page");

        press(&mut app, KeyCode::End);
        let last = screen(&mut app, 60, 12);
        assert!(
            last[..11].iter().any(|l| l.contains("Paragraph number 60.")),
            "{last:?}"
        );
        assert!(last[11].contains("100%"));

        press(&mut app, KeyCode::Char('g'));
        assert_eq!(screen(&mut app, 60, 12), first, "g goes back to the top");
        assert_eq!(press(&mut app, KeyCode::Char('q')), Flow::Quit);
        assert_eq!(
            app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)),
            Flow::Quit
        );
    }

    #[test]
    fn jumps_between_headings() {
        let src = format!("# One\n\n{}# Two\n\ntext\n", long_doc());
        let mut app = new_app(&src, "classic");
        screen(&mut app, 80, 10);
        assert_eq!(app.scroll, 0);
        press(&mut app, KeyCode::Char('n'));
        let at_two = app.scroll;
        assert!(at_two > 0 && app.rendered.headings.contains(&at_two));
        press(&mut app, KeyCode::Char('N'));
        assert_eq!(app.scroll, 0);
    }

    #[test]
    fn frame_key_and_messages() {
        let mut app = new_app("Hello", "bbs");
        let framed = screen(&mut app, 100, 12);
        assert!(framed.iter().any(|l| l.contains("▄█████▄")), "{framed:?}");
        press(&mut app, KeyCode::Char('F'));
        let plain = screen(&mut app, 100, 12);
        assert!(!plain.iter().any(|l| l.contains("▄█████▄")));
        assert!(plain[11].contains("frame off"), "{:?}", plain[11]);
        press(&mut app, KeyCode::Char('F'));
        assert!(screen(&mut app, 100, 12)[11].contains("frame on (skulls)"));

        let mut plain_theme = new_app("Hello", "default");
        press(&mut plain_theme, KeyCode::Char('F'));
        assert!(screen(&mut plain_theme, 60, 5)[4].contains("this theme has no frame"));
        press(&mut plain_theme, KeyCode::Char('r'));
        assert!(screen(&mut plain_theme, 60, 5)[4].contains("stdin can't be reloaded"));
    }

    #[test]
    fn tiny_windows_do_not_panic() {
        let mut app = new_app(&long_doc(), "bbs");
        for (w, h) in [(1, 1), (3, 2), (4, 2), (10, 3), (30, 5)] {
            screen(&mut app, w, h);
            press(&mut app, KeyCode::End);
            press(&mut app, KeyCode::PageUp);
        }
    }

    fn status(width: usize, frame_key: bool) -> String {
        status_text(&StatusParts {
            title: "README.md",
            theme: "bbs",
            position: "1/216    0%",
            percent: "0%",
            message: None,
            frame_key,
            ascii: false,
            width,
        })
    }

    #[test]
    fn status_shrinks_to_fit() {
        let wide = status(120, true);
        assert!(
            wide.contains("↑↓/space scroll") && wide.contains("F frame") && wide.contains("r reload"),
            "{wide}"
        );
        let medium = status(80, true);
        assert!(
            medium.contains("F frame") && medium.contains("r reload") && !medium.contains("scroll"),
            "{medium}"
        );
        for width in [20, 40, 62, 80, 120] {
            assert!(status(width, true).width() <= width, "{width}: {}", status(width, true));
        }
        assert!(!status(120, false).contains("F frame"));
    }
}
