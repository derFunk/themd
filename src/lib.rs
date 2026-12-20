//! themd renders Markdown for the terminal, with headings in big BBS-style fonts
//! (TheDraw, FIGlet and bitmap fonts), shareable themes and decorative ANSI frames.
//!
//! The binary is a thin layer over this library: [`markdown::parse`] turns Markdown into
//! blocks, [`theme::load`] finds a theme, and [`render::render_page`] lays the blocks out
//! as styled lines for a given width. [`ansi::write_lines`] prints them, the viewer (feature
//! `tui`) shows them in a scrolling view, and [`export`] turns them into HTML or SVG.
//!
//! Theme packages (`.themd`) can be checked and rendered in memory, without a disk or a
//! terminal: [`bundle::read`], then [`bundle::Package::theme`], [`preview::demo`] and
//! [`export::svg`]. Built without default features, the library compiles to WebAssembly.
//!
//! The `mermaid` feature (on by default) draws ```` ```mermaid ```` code blocks as line art.
//! The `publish` feature (on by default) uploads themes to the gallery on themd.sh.

pub mod ansi;
pub mod ansiart;
pub mod bundle;
pub mod config;
#[cfg(feature = "mermaid")]
pub mod diagram;
pub mod env;
pub mod export;
pub mod files;
pub mod font;
pub mod frame;
pub mod markdown;
pub mod preview;
#[cfg(feature = "publish")]
pub mod publish;
pub mod render;
pub mod theme;
#[cfg(feature = "tui")]
pub mod viewer;
