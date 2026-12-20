//! What themd reads from the environment, gathered in one place. The rest of the code gets
//! an [`Env`] passed in and never reads process-wide state, so tests can set it up freely.

use std::{ffi::OsString, path::PathBuf};

/// Settings that come from environment variables.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Env {
    /// The home folder, for `~/` in font and frame paths.
    pub home: Option<PathBuf>,
    /// The folder for own themes: `$XDG_CONFIG_HOME/themd/themes` or `~/.config/themd/themes`.
    pub themes_dir: Option<PathBuf>,
    /// The settings file, next to the themes folder: `.../themd/config.toml`.
    pub config_file: Option<PathBuf>,
    /// `NO_COLOR` is set to something.
    pub no_color: bool,
    /// The locale allows UTF-8 output.
    pub utf8: bool,
}

impl Env {
    /// Reads the environment of this process.
    pub fn from_process() -> Self {
        Self::from_vars(|name| std::env::var_os(name))
    }

    /// Builds the settings from a lookup function, so tests can pass their own variables.
    pub fn from_vars(var: impl Fn(&str) -> Option<OsString>) -> Self {
        let set = |name: &str| var(name).filter(|v| !v.is_empty());
        let home = set("HOME").or_else(|| set("USERPROFILE")).map(PathBuf::from);
        let config = set("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|h| h.join(".config")));
        Self {
            themes_dir: config.as_ref().map(|c| c.join("themd").join("themes")),
            config_file: config.map(|c| c.join("themd").join("config.toml")),
            home,
            no_color: set("NO_COLOR").is_some(),
            utf8: locale_is_utf8(&set),
        }
    }

    /// No home folder and no own themes: only built-in themes and explicit paths. For tests,
    /// and for checking that a theme package stands on its own.
    pub fn isolated() -> Self {
        Self {
            utf8: true,
            ..Self::default()
        }
    }
}

/// UTF-8 unless the locale says otherwise. Over SSH the locale variables are often not
/// forwarded at all, so missing variables count as UTF-8.
fn locale_is_utf8(var: &impl Fn(&str) -> Option<OsString>) -> bool {
    ["LC_ALL", "LC_CTYPE", "LANG"]
        .into_iter()
        .find_map(var)
        .is_none_or(|value| {
            let value = value.to_string_lossy().to_ascii_lowercase();
            value.contains("utf-8") || value.contains("utf8")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(vars: &[(&str, &str)]) -> Env {
        Env::from_vars(|name| vars.iter().find(|(n, _)| *n == name).map(|(_, v)| OsString::from(v)))
    }

    #[test]
    fn config_folder() {
        let e = env(&[("HOME", "/home/a")]);
        assert_eq!(e.themes_dir, Some(PathBuf::from("/home/a/.config/themd/themes")));
        assert_eq!(e.config_file, Some(PathBuf::from("/home/a/.config/themd/config.toml")));
        let e = env(&[("HOME", "/home/a"), ("XDG_CONFIG_HOME", "/cfg")]);
        assert_eq!(e.themes_dir, Some(PathBuf::from("/cfg/themd/themes")));
        let e = env(&[("HOME", "/home/a"), ("XDG_CONFIG_HOME", "")]);
        assert_eq!(e.themes_dir, Some(PathBuf::from("/home/a/.config/themd/themes")));
        assert_eq!(env(&[]).themes_dir, None);
        assert_eq!(env(&[]).config_file, None);
    }

    #[test]
    fn locale_and_colour() {
        assert!(env(&[]).utf8, "no locale (common over SSH) counts as UTF-8");
        assert!(env(&[("LANG", "de_DE.UTF-8")]).utf8);
        assert!(!env(&[("LANG", "C")]).utf8);
        assert!(!env(&[("LC_ALL", "C"), ("LANG", "en_US.UTF-8")]).utf8, "LC_ALL wins");
        assert!(env(&[("LC_ALL", ""), ("LANG", "en_US.utf8")]).utf8, "empty means unset");
        assert!(!env(&[]).no_color);
        assert!(!env(&[("NO_COLOR", "")]).no_color);
        assert!(env(&[("NO_COLOR", "1")]).no_color);
    }
}
