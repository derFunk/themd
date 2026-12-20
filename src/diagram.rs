//! Mermaid diagrams (```` ```mermaid ```` code blocks) as line art, through the `mmdflux`
//! crate. Flowcharts, sequence, class and state diagrams work; for anything else, or a
//! diagram with a mistake in it, the caller shows the source as a code block.

use mmdflux::{OutputFormat, RenderConfig, render_diagram};

/// The diagram as lines of text without trailing spaces, in box-drawing characters or, with
/// `ascii`, in plain ASCII. `None` when mmdflux cannot draw it.
pub fn mermaid(src: &str, ascii: bool) -> Option<Vec<String>> {
    let format = if ascii { OutputFormat::Ascii } else { OutputFormat::Text };
    let text = render_diagram(src, format, &RenderConfig::default()).ok()?;
    let mut lines: Vec<String> = text.lines().map(|l| l.trim_end().to_string()).collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    let first = lines.iter().position(|l| !l.is_empty())?;
    lines.drain(..first);
    Some(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flowchart() {
        let lines = mermaid("graph LR\n  A-->B", false).unwrap();
        assert_eq!(lines, ["┌───┐    ┌───┐", "│ A │───►│ B │", "└───┘    └───┘"]);
        let lines = mermaid("graph LR\n  A-->B", true).unwrap();
        assert_eq!(lines, ["+---+    +---+", "| A |--->| B |", "+---+    +---+"]);
    }

    #[test]
    fn other_supported_kinds() {
        let sequence = mermaid("sequenceDiagram\n  Alice->>Bob: Hello", false).unwrap();
        assert!(sequence.iter().any(|l| l.contains("Hello")), "{sequence:?}");
        let class = mermaid("classDiagram\n  Animal <|-- Duck", false).unwrap();
        assert!(class.iter().any(|l| l.contains("Duck")), "{class:?}");
        let state = mermaid("stateDiagram-v2\n  [*] --> Still\n  Still --> [*]", false).unwrap();
        assert!(state.iter().any(|l| l.contains("Still")), "{state:?}");
    }

    #[test]
    fn ascii_has_no_box_drawing() {
        let src = "graph TD\n  A[Start] --> B{Is it?}\n  B -->|Yes| C[OK]\n  B -->|No| D[End]";
        for line in mermaid(src, true).unwrap() {
            assert!(line.is_ascii(), "{line}");
        }
    }

    #[test]
    fn unknown_or_broken_diagrams_are_none() {
        assert_eq!(mermaid("pie title Pets\n  \"Dogs\" : 386", false), None);
        assert_eq!(mermaid("graph TD\n  A-->", false), None);
        assert_eq!(mermaid("", false), None);
        assert_eq!(mermaid("just some words", false), None);
    }
}
