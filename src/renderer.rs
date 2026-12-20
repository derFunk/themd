//! The stable entry point for using themd from another program: build a [`Renderer`] once,
//! then turn Markdown into ANSI text, ratatui lines, HTML or SVG.

use ratatui::text::Line;

use crate::{
    Error, ansi, bundle,
    env::Env,
    export,
    markdown::{self, Block},
    render,
    theme::{self, Theme},
};

/// Width in columns when none is set: the classic terminal width.
const DEFAULT_WIDTH: usize = 80;

/// Renders Markdown with a theme at a given width.
///
/// ```
/// let renderer = themd::Renderer::builder().theme("bbs").width(60).build()?;
/// let text = renderer.render_ansi("# Hello\n\nSome *Markdown*.");
/// print!("{text}");
/// # Ok::<(), themd::Error>(())
/// ```
///
/// Building loads the theme and its fonts once; rendering after that does no I/O. A
/// renderer is cheap to keep around, and [`set_width`](Self::set_width) adapts it when
/// the terminal is resized.
pub struct Renderer {
    theme: Theme,
    width: usize,
    max_width: usize,
    frame: bool,
    color: bool,
}

/// Sets up a [`Renderer`]. Get one from [`Renderer::builder`].
///
/// Without any settings it renders with the built-in `default` theme, 80 columns wide,
/// with the theme's frame and with colours.
#[must_use]
pub struct RendererBuilder {
    source: Source,
    width: usize,
    max_width: Option<usize>,
    frame: bool,
    color: bool,
    ascii: bool,
}

/// Where the theme comes from.
enum Source {
    Builtin(String),
    Lookup(Env, String),
    Package(Vec<u8>),
    Theme(Box<Theme>),
}

/// Names of the themes built into themd, such as `default`, `bbs` and `space`.
pub fn builtin_themes() -> Vec<&'static str> {
    theme::builtin_names().collect()
}

impl Renderer {
    /// Starts setting up a renderer.
    pub fn builder() -> RendererBuilder {
        RendererBuilder {
            source: Source::Builtin("default".into()),
            width: DEFAULT_WIDTH,
            max_width: None,
            frame: true,
            color: true,
            ascii: false,
        }
    }

    /// Changes the width in columns, for example after the terminal was resized.
    pub fn set_width(&mut self, width: usize) {
        self.width = width.max(1);
    }

    /// The width in columns that the renderer lays the document out for.
    pub fn width(&self) -> usize {
        self.width
    }

    /// The loaded theme.
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Renders Markdown as lines of styled ratatui spans, ready for a `Paragraph` or any
    /// other widget. The lines hold no control characters.
    ///
    /// The types come from the `ratatui` version that themd uses, re-exported as
    /// [`themd::ratatui`](crate::ratatui).
    pub fn render_lines(&self, markdown: &str) -> Vec<Line<'static>> {
        self.render_blocks(&markdown::parse(markdown))
    }

    /// Like [`render_lines`](Self::render_lines), for a document parsed earlier with
    /// [`markdown::parse`]. Saves parsing again when only the width changes.
    pub fn render_blocks(&self, blocks: &[Block]) -> Vec<Line<'static>> {
        let (rendered, _) = render::render_page(blocks, &self.theme, self.width, self.max_width, self.frame);
        let mut lines = rendered.lines;
        if !self.color {
            render::strip_colors(&mut lines);
        }
        lines
    }

    /// Renders Markdown as text with ANSI escape codes, one line per `\n`. Without colour
    /// (see [`RendererBuilder::color`]) it holds no escape codes at all.
    pub fn render_ansi(&self, markdown: &str) -> String {
        let lines = self.render_lines(markdown);
        let mut out = Vec::new();
        // Writing into a Vec cannot fail.
        let _ = ansi::write_lines(&mut out, &lines, self.color);
        // The lines are built from `&str` and `char`s, so they are UTF-8.
        String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
    }

    /// Renders Markdown as an HTML `<pre>` block with inline styles, in the VGA colours.
    pub fn render_html(&self, markdown: &str) -> String {
        export::html(&self.render_lines(markdown), &export::Options::default())
    }

    /// Renders Markdown as an SVG picture of the terminal, in the VGA colours.
    pub fn render_svg(&self, markdown: &str) -> String {
        export::svg(&self.render_lines(markdown), &export::Options::default())
    }
}

impl RendererBuilder {
    /// Uses a built-in theme. Reads nothing from the disk or the environment.
    /// [`builtin_themes`] lists the names.
    pub fn theme(mut self, name: impl Into<String>) -> Self {
        self.source = Source::Builtin(name.into());
        self
    }

    /// Finds a theme the way the `themd` command does with `-t`: own themes in the user's
    /// config folder first, then built-in themes; a path to a `.toml` file or a theme
    /// folder also works. Use [`Env::from_process`] for the real environment.
    pub fn theme_lookup(mut self, env: Env, name: impl Into<String>) -> Self {
        self.source = Source::Lookup(env, name.into());
        self
    }

    /// Uses the theme in a `.themd` package, such as a download from themd.sh. The
    /// package is checked and loaded in memory: nothing is installed or written.
    pub fn theme_package(mut self, bytes: impl Into<Vec<u8>>) -> Self {
        self.source = Source::Package(bytes.into());
        self
    }

    /// Uses a theme that is already loaded.
    pub fn theme_loaded(mut self, theme: Theme) -> Self {
        self.source = Source::Theme(Box::new(theme));
        self
    }

    /// Width in columns, frame included (default 80).
    pub fn width(mut self, width: usize) -> Self {
        self.width = width.max(1);
        self
    }

    /// Widest the text may get, frame not counted; 0 means no limit. Without this the
    /// theme decides (`max_width` in the theme file), like in the `themd` viewer.
    pub fn max_width(mut self, max_width: usize) -> Self {
        self.max_width = Some(max_width);
        self
    }

    /// Draws the theme's frame around the document when one fits (default `true`).
    pub fn frame(mut self, frame: bool) -> Self {
        self.frame = frame;
        self
    }

    /// Keeps colours (default `true`). Bold, italic and the like stay either way. The
    /// library does not read `NO_COLOR`; check it yourself, or use [`Env::no_color`].
    pub fn color(mut self, color: bool) -> Self {
        self.color = color;
        self
    }

    /// Uses only ASCII characters, for terminals without UTF-8 (default `false`).
    /// [`Env::utf8`] tells whether the locale allows UTF-8.
    pub fn ascii(mut self, ascii: bool) -> Self {
        self.ascii = ascii;
        self
    }

    /// Loads the theme and its fonts.
    pub fn build(self) -> Result<Renderer, Error> {
        let theme = match self.source {
            Source::Builtin(name) => {
                if !theme::builtin_names().any(|n| n == name) {
                    return Err(Error::UnknownTheme { name });
                }
                theme::load(&Env::isolated(), &format!("builtin:{name}"), self.ascii)
                    .map_err(|e| Error::Theme { name, source: e.into() })?
            }
            Source::Lookup(env, name) => {
                theme::load(&env, &name, self.ascii).map_err(|e| Error::Theme { name, source: e.into() })?
            }
            Source::Package(bytes) => {
                let package = bundle::read(&bytes).map_err(|e| Error::Package { source: e.into() })?;
                package.theme(self.ascii).map_err(|e| Error::Theme {
                    name: package.name.clone(),
                    source: e.into(),
                })?
            }
            Source::Theme(theme) => *theme,
        };
        let max_width = self.max_width.unwrap_or(usize::from(theme.max_width));
        Ok(Renderer {
            theme,
            width: self.width,
            max_width,
            frame: self.frame,
            color: self.color,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "# Title\n\nSome **bold** text.\n\n- one\n- two\n";

    #[test]
    fn every_builtin_theme_builds_and_renders() {
        for name in builtin_themes() {
            let renderer = Renderer::builder().theme(name).build().unwrap();
            assert!(!renderer.render_lines(DOC).is_empty(), "{name}");
        }
    }

    #[test]
    fn unknown_builtin_theme_is_a_typed_error() {
        let Err(error) = Renderer::builder().theme("nope").build() else {
            panic!("expected an error");
        };
        assert!(matches!(&error, Error::UnknownTheme { name } if name == "nope"));
        assert!(error.to_string().contains("bbs"));
    }

    #[test]
    fn builtin_theme_never_reads_a_path() {
        // A path is not a built-in theme name, even if the file exists.
        let result = Renderer::builder().theme("Cargo.toml").build();
        assert!(matches!(result, Err(Error::UnknownTheme { .. })));
    }

    #[test]
    fn lines_fit_the_width() {
        let renderer = Renderer::builder().theme("bbs").width(50).build().unwrap();
        for line in renderer.render_lines(DOC) {
            assert!(line.width() <= 50, "{line:?}");
        }
    }

    #[test]
    fn no_color_means_no_escape_codes() {
        let renderer = Renderer::builder().color(false).build().unwrap();
        let text = renderer.render_ansi(DOC);
        assert!(!text.contains('\x1b'));
        assert!(text.contains("bold"));
    }

    #[test]
    fn color_output_has_escape_codes() {
        let text = Renderer::builder().build().unwrap().render_ansi(DOC);
        assert!(text.contains("\x1b["));
    }

    #[test]
    fn set_width_changes_the_layout() {
        let mut renderer = Renderer::builder()
            .frame(false)
            .max_width(0)
            .width(100)
            .build()
            .unwrap();
        let wide = renderer.render_lines(DOC);
        renderer.set_width(30);
        let narrow = renderer.render_lines(DOC);
        assert!(narrow.iter().all(|l| l.width() <= 30));
        assert_ne!(wide, narrow);
    }

    #[test]
    fn html_and_svg() {
        let renderer = Renderer::builder().build().unwrap();
        assert!(renderer.render_html(DOC).starts_with("<pre"));
        assert!(renderer.render_svg(DOC).contains("<svg"));
    }

    #[test]
    fn broken_package_is_a_typed_error() {
        let result = Renderer::builder().theme_package(b"not a package".to_vec()).build();
        assert!(matches!(result, Err(Error::Package { .. })));
    }
}
