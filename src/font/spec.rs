//! Font specs as written in themes: `tdf:fonts/acid.tdf#2`, `tdf:builtin`,
//! `figlet:big.flf`, `figlet:standard` or `bitmap:half:bold`.

use std::{fmt, path::Path, str::FromStr};

use anyhow::{Result, bail};

use super::{BigFont, BitmapFont, FigletFont, TdfFont};
use crate::files::Files;

/// One entry of a heading's `fonts` list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontSpec {
    /// A font in a TheDraw file, picked by index or name (`None`: the first one).
    Tdf { path: String, selector: Option<String> },
    /// The TheDraw font that comes with themd.
    TdfBuiltin,
    /// A FIGlet font file.
    Figlet(String),
    /// FIGlet's standard font, built into themd.
    FigletStandard,
    /// A font drawn with block characters, such as `half` or `half:bold`.
    Bitmap(String),
}

impl FontSpec {
    /// The font file this spec reads, if it reads one.
    pub fn file(&self) -> Option<&str> {
        match self {
            Self::Tdf { path, .. } | Self::Figlet(path) => Some(path),
            Self::TdfBuiltin | Self::FigletStandard | Self::Bitmap(_) => None,
        }
    }

    /// Points the spec at another file; does nothing for specs without a file.
    pub fn set_file(&mut self, file: String) {
        if let Self::Tdf { path, .. } | Self::Figlet(path) = self {
            *path = file;
        }
    }

    /// Loads the font. Relative paths are relative to `base_dir`.
    pub fn load(&self, base_dir: Option<&Path>, files: &dyn Files) -> Result<Box<dyn BigFont>> {
        Ok(match self {
            Self::Tdf { path, selector } => Box::new(TdfFont::load(path, selector.as_deref(), base_dir, files)?),
            Self::TdfBuiltin => Box::new(TdfFont::load("builtin", None, None, files)?),
            Self::Figlet(path) => Box::new(FigletFont::load(path, base_dir, files)?),
            Self::FigletStandard => Box::new(FigletFont::load("standard", None, files)?),
            Self::Bitmap(style) => Box::new(BitmapFont::from_spec(style)?),
        })
    }
}

impl FromStr for FontSpec {
    type Err = anyhow::Error;

    fn from_str(spec: &str) -> Result<Self> {
        let (kind, arg) = spec.split_once(':').unwrap_or((spec, ""));
        Ok(match (kind, arg) {
            ("tdf", "builtin") => Self::TdfBuiltin,
            ("tdf", "") => bail!("'{spec}' needs a file: tdf:FILE.tdf or tdf:FILE.tdf#INDEX"),
            ("tdf", _) => match arg.rsplit_once('#') {
                Some((path, selector)) => Self::Tdf {
                    path: path.into(),
                    selector: Some(selector.into()),
                },
                None => Self::Tdf {
                    path: arg.into(),
                    selector: None,
                },
            },
            ("figlet", "" | "standard") => Self::FigletStandard,
            ("figlet", _) => Self::Figlet(arg.into()),
            ("bitmap", _) => Self::Bitmap(arg.into()),
            _ => bail!("unknown font type '{kind}' in '{spec}' (expected figlet:…, bitmap:… or tdf:…)"),
        })
    }
}

impl fmt::Display for FontSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tdf { path, selector: None } => write!(f, "tdf:{path}"),
            Self::Tdf {
                path,
                selector: Some(selector),
            } => write!(f, "tdf:{path}#{selector}"),
            Self::TdfBuiltin => f.write_str("tdf:builtin"),
            Self::Figlet(path) => write!(f, "figlet:{path}"),
            Self::FigletStandard => f.write_str("figlet:standard"),
            Self::Bitmap(style) => write!(f, "bitmap:{style}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_prints_back() {
        for spec in [
            "tdf:fonts/a.tdf",
            "tdf:fonts/a.tdf#2",
            "tdf:My Font.tdf#Name",
            "tdf:builtin",
            "figlet:big.flf",
            "figlet:standard",
            "bitmap:half:bold",
        ] {
            assert_eq!(spec.parse::<FontSpec>().unwrap().to_string(), spec);
        }
        assert_eq!("figlet:".parse::<FontSpec>().unwrap(), FontSpec::FigletStandard);
        assert!("tdf:".parse::<FontSpec>().is_err());
        assert!("ttf:x.ttf".parse::<FontSpec>().is_err());
    }

    #[test]
    fn file_and_set_file() {
        let mut spec: FontSpec = "tdf:a.tdf#3".parse().unwrap();
        assert_eq!(spec.file(), Some("a.tdf"));
        spec.set_file("/abs/fonts/a.tdf".into());
        assert_eq!(spec.to_string(), "tdf:/abs/fonts/a.tdf#3");
        assert_eq!("tdf:builtin".parse::<FontSpec>().unwrap().file(), None);
        assert_eq!("bitmap:half".parse::<FontSpec>().unwrap().file(), None);
    }
}
