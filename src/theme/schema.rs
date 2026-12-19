//! The theme file as written in TOML, before defaults and fonts are resolved.

use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct StyleDef {
    pub(super) color: Option<String>,
    pub(super) bg: Option<String>,
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) underline: bool,
    pub(super) strike: bool,
    pub(super) dim: bool,
}

/// Room inside code blocks, between their background and the code.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct CodeDef {
    /// Empty columns left and right.
    pub(super) padding: u8,
    /// Empty rows above and below.
    pub(super) padding_y: u8,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct HeadingDef {
    pub(super) fonts: Vec<String>,
    pub(super) align: HAlign,
    pub(super) uppercase: bool,
    #[serde(default = "yes")]
    pub(super) font_colors: bool,
    pub(super) space_before: u8,
    pub(super) space_after: u8,
    #[serde(flatten)]
    pub(super) style: StyleDef,
}

pub(super) fn yes() -> bool {
    true
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Default, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum BorderKind {
    Single,
    #[default]
    Rounded,
    Double,
    Heavy,
    Ascii,
}

#[derive(Debug, Deserialize)]
#[serde(default)]
pub(super) struct FrameDef {
    /// Frames to try in order; "none" ends the list.
    pub(super) frames: Vec<String>,
    /// Draw coloured frames in their own colours (through the palette) instead of `color`.
    pub(super) colors: bool,
    #[serde(flatten)]
    pub(super) style: StyleDef,
}

impl Default for FrameDef {
    fn default() -> Self {
        Self {
            frames: Vec::new(),
            colors: true,
            style: StyleDef::default(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct HeadingsDef {
    pub(super) h1: HeadingDef,
    pub(super) h2: HeadingDef,
    pub(super) h3: HeadingDef,
    pub(super) h4: HeadingDef,
    pub(super) h5: HeadingDef,
    pub(super) h6: HeadingDef,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct StylesDef {
    pub(super) text: StyleDef,
    pub(super) strong: StyleDef,
    pub(super) emphasis: StyleDef,
    pub(super) strike: StyleDef,
    pub(super) code: StyleDef,
    pub(super) link: StyleDef,
    pub(super) quote: StyleDef,
    pub(super) quote_bar: StyleDef,
    pub(super) code_block: StyleDef,
    pub(super) code_lang: StyleDef,
    pub(super) bullet: StyleDef,
    pub(super) rule: StyleDef,
    pub(super) table_border: StyleDef,
    pub(super) table_header: StyleDef,
    pub(super) status_bar: StyleDef,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct SymbolsDef {
    pub(super) bullets: Vec<String>,
    pub(super) quote_bar: String,
    pub(super) rule: String,
    pub(super) task_done: String,
    pub(super) task_open: String,
    pub(super) ellipsis: String,
    pub(super) table_border: BorderKind,
}

/// Who made a font in a theme, and under which terms it may be passed on.
#[allow(dead_code)] // documentation for people; themd only checks that it parses
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct FontCredit {
    pub(super) file: String,
    pub(super) name: String,
    pub(super) author: String,
    pub(super) source: String,
    pub(super) license: String,
}

#[allow(dead_code)] // the metadata and `extends` are read from the TOML value, not from here
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct ThemeFile {
    /// The `.themd` format version the theme was packed with (see `bundle::FORMAT`).
    pub(super) format: u32,
    pub(super) name: String,
    pub(super) author: String,
    pub(super) version: String,
    pub(super) description: String,
    pub(super) license: String,
    pub(super) fonts: Vec<FontCredit>,
    pub(super) extends: Option<String>,
    pub(super) max_width: u16,
    pub(super) margin: u16,
    pub(super) palette: Vec<String>,
    pub(super) heading: HeadingsDef,
    pub(super) frame: FrameDef,
    pub(super) code: CodeDef,
    pub(super) styles: StylesDef,
    pub(super) symbols: SymbolsDef,
}
