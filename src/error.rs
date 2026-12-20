//! The error type of the [`Renderer`](crate::Renderer) API.

use std::fmt;

/// The underlying cause of an [`Error`]. Its [`source`](std::error::Error::source) chain
/// has the details, such as which font file is missing.
pub type Cause = Box<dyn std::error::Error + Send + Sync + 'static>;

/// Why a [`Renderer`](crate::Renderer) could not be built.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// [`RendererBuilder::theme`](crate::RendererBuilder::theme) got a name that is not a
    /// built-in theme. [`builtin_themes`](crate::builtin_themes) lists them.
    UnknownTheme { name: String },
    /// A theme was found but cannot be used: invalid TOML, a missing font file, a bad
    /// colour and so on. Also returned when a theme name or path leads nowhere.
    Theme { name: String, source: Cause },
    /// The bytes are not a usable `.themd` theme package.
    Package { source: Cause },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTheme { name } => write!(
                f,
                "'{name}' is not a built-in theme (built-in themes: {})",
                crate::builtin_themes().join(", ")
            ),
            Self::Theme { name, .. } => write!(f, "cannot load theme '{name}'"),
            Self::Package { .. } => f.write_str("not a usable theme package"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::UnknownTheme { .. } => None,
            Self::Theme { source, .. } | Self::Package { source } => Some(source.as_ref()),
        }
    }
}
