//! themd renders Markdown for the terminal, with headings in big BBS-style fonts
//! (TheDraw, FIGlet and bitmap fonts), shareable themes and decorative ANSI frames.
//!
//! # Quick start
//!
//! ```
//! let renderer = themd::Renderer::builder()
//!     .theme("bbs")   // a built-in theme; see themd::builtin_themes()
//!     .width(72)
//!     .build()?;
//! print!("{}", renderer.render_ansi("# Release notes\n\n- Faster\n- Shinier"));
//! # Ok::<(), themd::Error>(())
//! ```
//!
//! [`Renderer`] is the main entry point. It turns Markdown into
//!
//! - ANSI text for printing ([`Renderer::render_ansi`]),
//! - ratatui lines for your own TUI ([`Renderer::render_lines`]),
//! - HTML or SVG ([`Renderer::render_html`], [`Renderer::render_svg`]).
//!
//! The theme can be a built-in one ([`RendererBuilder::theme`]), found like the `themd`
//! command finds it, including the user's own themes ([`RendererBuilder::theme_lookup`]),
//! or a `.themd` package from memory ([`RendererBuilder::theme_package`]).
//!
//! # Features
//!
//! For a library, turn the default features off: they add the `themd` command, its
//! viewer and the upload to themd.sh.
//!
//! ```toml
//! [dependencies]
//! themd = { version = "0.3", default-features = false, features = ["mermaid"] }
//! ```
//!
//! - `mermaid` (default): draws ```` ```mermaid ```` code blocks as line art.
//! - `tui` (default): the terminal viewer and the `themd` binary.
//! - `publish` (default): `themd --publish`, uploads themes to the gallery on themd.sh.
//!
//! Without default features the library has no terminal code and compiles to WebAssembly.
//!
//! # ratatui
//!
//! [`Renderer::render_lines`] returns `ratatui::text::Line`. themd re-exports the ratatui
//! version it uses as [`themd::ratatui`](ratatui); a new ratatui version means a new
//! minor version of themd while themd is below 1.0.
//!
//! # Lower-level modules
//!
//! [`markdown`], [`theme`], [`render`], [`ansi`], [`export`], [`bundle`] and [`preview`]
//! are the steps the [`Renderer`] puts together: [`markdown::parse`] turns Markdown into
//! blocks, [`theme::load`] finds a theme, [`render::render_page`] lays out the blocks as
//! styled lines, and [`ansi`] and [`export`] write them out. Theme packages (`.themd`) can
//! be checked and rendered in memory with [`bundle::read`] and [`preview::demo`].
//! These modules are public but may change between minor versions more than the
//! [`Renderer`] API does.

pub mod ansi;
pub mod bundle;
pub mod env;
mod error;
pub mod export;
pub mod files;
pub mod markdown;
pub mod preview;
pub mod render;
mod renderer;
pub mod theme;

// Used by the themd binary and its tests; not part of the library API.
#[doc(hidden)]
pub mod ansiart;
#[doc(hidden)]
pub mod config;
#[cfg(feature = "mermaid")]
#[doc(hidden)]
pub mod diagram;
#[doc(hidden)]
pub mod font;
#[doc(hidden)]
pub mod frame;
#[cfg(feature = "publish")]
#[doc(hidden)]
pub mod publish;
#[cfg(feature = "tui")]
#[doc(hidden)]
pub mod viewer;

pub use error::{Cause, Error};
pub use renderer::{Renderer, RendererBuilder, builtin_themes};

/// The ratatui version whose types [`Renderer::render_lines`] returns.
pub use ratatui;
