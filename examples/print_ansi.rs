//! Prints a Markdown snippet with a built-in theme, the way a command-line tool would
//! print its help text or release notes.
//!
//! `cargo run --example print_ansi -- bbs`

use std::io::{IsTerminal, stdout};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let theme = std::env::args().nth(1).unwrap_or_else(|| "default".into());
    let env = themd::env::Env::from_process();

    let renderer = themd::Renderer::builder()
        .theme(theme)
        .width(72)
        .color(stdout().is_terminal() && !env.no_color)
        .ascii(!env.utf8)
        .build()?;

    print!(
        "{}",
        renderer.render_ansi(
            "# Release notes\n\n\
             Version **0.3** is out.\n\n\
             - Faster startup\n\
             - A `Renderer` API for other programs\n\n\
             > Thanks to everyone who tried it!\n"
        )
    );
    Ok(())
}
