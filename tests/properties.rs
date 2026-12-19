//! Property tests: random input must never crash a parser, and rendered text must never be
//! wider than the room it was given, whatever the document, theme or width.

use proptest::prelude::*;
use ratatui::text::Span;
use themd::{ansiart, env::Env, font, frame, markdown, render, theme};
use unicode_width::UnicodeWidthStr;

/// Markdown-ish text: mostly the characters Markdown cares about, plus some wide and
/// combining ones.
fn markdownish() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        Just("# ".to_string()),
        Just("## ".to_string()),
        Just("\n".to_string()),
        Just("\n\n".to_string()),
        Just("- ".to_string()),
        Just("1. ".to_string()),
        Just("> ".to_string()),
        Just("**".to_string()),
        Just("*".to_string()),
        Just("`".to_string()),
        Just("```\n".to_string()),
        Just("| a | b |\n|---|--:|\n".to_string()),
        Just("---\n".to_string()),
        Just("- [x] ".to_string()),
        Just("[link](https://example.com)".to_string()),
        Just("日本語".to_string()),
        Just("é".to_string()),
        Just("–".to_string()),
        Just("\t".to_string()),
        "[a-zA-Z0-9 ]{1,30}",
    ];
    prop::collection::vec(piece, 0..40).prop_map(|pieces| pieces.concat())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 200, ..ProptestConfig::default() })]

    #[test]
    fn rendered_lines_fit_the_width(
        src in markdownish(),
        // Below about 10 columns, list markers and quote bars alone fill the line.
        width in 10usize..160,
        theme_index in 0usize..3,
        framed: bool,
        ascii: bool,
    ) {
        let name = ["default", "classic", "bbs"][theme_index];
        let theme = theme::load(&Env::isolated(), name, ascii).unwrap();
        let doc = markdown::parse(&src);
        let (rendered, total) = render::render_page(&doc, &theme, width, 0, framed);
        for line in &rendered.lines {
            let w: usize = line.spans.iter().map(|s| s.content.width()).sum();
            prop_assert!(w <= width, "{name} at {width}: {w} columns: {line:?}");
        }
        prop_assert!(total <= width);
        if ascii {
            prop_assert!(rendered.lines.iter().flat_map(|l| &l.spans).all(|s| s.content.is_ascii()));
        }
    }

    #[test]
    fn wrap_keeps_every_word_and_fits(words in prop::collection::vec("[a-z日é]{1,12}", 1..30), width in 2usize..60) {
        let text = words.join(" ");
        let lines = render::wrap(&[Span::raw(text.clone())], width);
        let joined: String = lines
            .iter()
            .flat_map(|l| &l.spans)
            .map(|s| s.content.as_ref())
            .collect::<String>();
        let squeeze = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        prop_assert_eq!(squeeze(&joined), squeeze(&text), "no text is lost");
        for line in &lines {
            let w: usize = line.spans.iter().map(|s| s.content.width()).sum();
            prop_assert!(w <= width, "{} columns at width {}", w, width);
        }
    }

    #[test]
    fn ansi_parser_takes_any_bytes(bytes in prop::collection::vec(any::<u8>(), 0..2000)) {
        let grid = ansiart::parse(&bytes);
        if let Some(first) = grid.first() {
            prop_assert!(grid.iter().all(|row| row.len() == first.len()), "rows are the same length");
        }
    }

    #[test]
    fn tdf_parser_takes_any_bytes(bytes in prop::collection::vec(any::<u8>(), 0..4000)) {
        let _ = font::tdf::parse(&bytes);
    }

    #[test]
    fn tdf_parser_survives_damaged_fonts(flips in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..20)) {
        let mut bytes = std::fs::read("fonts/themd.tdf").unwrap();
        for (index, value) in flips {
            let i = index.index(bytes.len());
            bytes[i] = value;
        }
        if let Ok(fonts) = font::tdf::parse(&bytes) {
            for f in &fonts {
                use font::BigFont;
                let _ = f.render("Hello BBS 123");
            }
        }
    }

    #[test]
    fn frame_parser_takes_any_text(src in "[a-z_=\\[\\]0-9\"', \\n#]{0,300}") {
        let _ = frame::parse(&src, None, &themd::files::Disk);
    }

    #[test]
    fn font_specs_print_back(path in "[a-zA-Z0-9_ ./-]{1,20}", selector in proptest::option::of("[a-zA-Z0-9]{1,6}")) {
        let text = match &selector {
            Some(sel) => format!("tdf:{path}#{sel}"),
            None => format!("tdf:{path}"),
        };
        if let Ok(spec) = text.parse::<font::FontSpec>() {
            prop_assert_eq!(spec.to_string(), text);
        }
    }

    #[test]
    fn install_refuses_garbage(bytes in prop::collection::vec(any::<u8>(), 0..3000)) {
        let dir = tempfile::tempdir().unwrap();
        let package = dir.path().join("x.themd");
        std::fs::write(&package, &bytes).unwrap();
        let themes = dir.path().join("themes");
        prop_assert!(themd::bundle::install(&package, &themes, false).is_err());
    }
}
