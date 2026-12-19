//! Renders a fixed document with every built-in theme at several widths and compares the
//! result with the files in `tests/snapshots/`. After an intended change, review the diff
//! and update with `INSTA_UPDATE=always cargo test --test snapshots` (or `cargo insta review`).

use themd::{ansi, env::Env, markdown, render, theme};

const SAMPLE: &str = include_str!("fixtures/sample.md");

fn page(theme_name: &str, width: usize, ascii: bool, framed: bool, color: bool) -> String {
    let theme = theme::load(&Env::isolated(), theme_name, ascii).expect("built-in theme loads");
    let doc = markdown::parse(SAMPLE);
    let (rendered, _) = render::render_page(&doc, &theme, width, 0, framed);
    let mut out = Vec::new();
    ansi::write_lines(&mut out, &rendered.lines, color).expect("writing to memory works");
    String::from_utf8(out).expect("themd writes UTF-8")
}

#[test]
fn themes_at_widths() {
    for theme in ["default", "classic", "bbs"] {
        for width in [40, 80, 120] {
            insta::assert_snapshot!(format!("{theme}_{width}"), page(theme, width, false, true, false));
        }
    }
}

#[test]
fn ascii_mode() {
    let text = page("bbs", 80, true, true, false);
    assert!(text.is_ascii(), "ASCII mode writes only ASCII");
    insta::assert_snapshot!("bbs_80_ascii", text);
}

#[test]
fn without_frame() {
    insta::assert_snapshot!("bbs_80_no_frame", page("bbs", 80, false, false, false));
}

#[test]
fn colours() {
    insta::assert_snapshot!("bbs_80_colour", page("bbs", 80, false, true, true));
}

#[test]
fn themed_colours() {
    for theme in [
        "space", "hacker", "80s", "alien", "medieval", "ghosts", "jungle", "grid", "90s", "disco",
    ] {
        insta::assert_snapshot!(format!("{theme}_80_colour"), page(theme, 80, false, true, true));
    }
}

#[test]
fn never_wider_than_the_window() {
    for theme in [
        "default", "classic", "bbs", "space", "hacker", "80s", "alien", "medieval", "ghosts", "jungle", "grid", "90s",
        "disco",
    ] {
        for width in [20, 33, 40, 57, 58, 80, 121] {
            for line in page(theme, width, false, true, false).lines() {
                let w = unicode_width::UnicodeWidthStr::width(line);
                assert!(w <= width, "{theme} at {width}: line is {w} wide: {line:?}");
            }
        }
    }
}
