//! The user's settings in `config.toml`, next to the themes folder
//! (`~/.config/themd/config.toml`). For now it holds one thing: the default theme, which
//! `themd --set-default NAME` writes.
//!
//! ```toml
//! theme = "bbs"
//! ```
//!
//! The theme comes from `-t`, else from `THEMD_THEME`, else from this file, else `default`.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};

/// The settings in `config.toml`. A missing file means no settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    /// The theme to use when neither `-t` nor `THEMD_THEME` names one.
    pub theme: Option<String>,
}

/// Reads the settings. A missing file is fine; a broken one is an error, so a typo does not
/// silently fall back to the default theme.
pub fn read(path: &Path) -> Result<Config> {
    let Some(table) = read_table(path)? else {
        return Ok(Config::default());
    };
    let theme = match table.get("theme") {
        None => None,
        Some(toml::Value::String(name)) => Some(name.trim().to_string()).filter(|n| !n.is_empty()),
        Some(_) => bail!(
            "`theme` in {} must be the name of a theme, like theme = \"bbs\"",
            path.display()
        ),
    };
    Ok(Config { theme })
}

/// Sets the default theme in `config.toml` and keeps any other settings in it. Creates the
/// file and its folder when needed.
pub fn set_theme(path: &Path, name: &str) -> Result<()> {
    let mut table = read_table(path)?.unwrap_or_default();
    table.insert("theme".into(), toml::Value::String(name.to_string()));
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    let text = format!(
        "# Settings for themd. `themd --set-default NAME` changes the theme.\n{}",
        toml::to_string(&table).context("cannot write the settings")?
    );
    fs::write(path, text).with_context(|| format!("cannot write {}", path.display()))
}

/// What to store for a theme given on the command line: a theme name as it is, a path to a
/// theme file or folder as a full path, so it still works from another folder.
pub fn theme_reference(name: &str) -> PathBuf {
    let path = Path::new(name);
    let is_theme_path = path.is_file() || path.join(crate::theme::THEME_FILE).is_file();
    if is_theme_path && let Ok(full) = path.canonicalize() {
        return full;
    }
    PathBuf::from(name)
}

fn read_table(path: &Path) -> Result<Option<toml::Table>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("cannot read {}", path.display())),
    };
    let table = toml::from_str(&text).with_context(|| format!("{} is not valid TOML", path.display()))?;
    Ok(Some(table))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_means_no_settings() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(&dir.path().join("config.toml")).unwrap(), Config::default());
    }

    #[test]
    fn set_then_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("themd").join("config.toml");
        set_theme(&path, "bbs").unwrap();
        assert_eq!(read(&path).unwrap().theme.as_deref(), Some("bbs"));
        set_theme(&path, "80s").unwrap();
        assert_eq!(read(&path).unwrap().theme.as_deref(), Some("80s"));
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# Settings for themd."), "{text}");
    }

    #[test]
    fn keeps_other_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(&path, "future = 3\ntheme = \"bbs\"\n").unwrap();
        set_theme(&path, "space").unwrap();
        let table: toml::Table = toml::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(table["future"].as_integer(), Some(3));
        assert_eq!(table["theme"].as_str(), Some("space"));
    }

    #[test]
    fn broken_files_are_errors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(&path, "theme = \n").unwrap();
        assert!(read(&path).unwrap_err().to_string().contains("not valid TOML"));
        fs::write(&path, "theme = 3\n").unwrap();
        assert!(
            read(&path)
                .unwrap_err()
                .to_string()
                .contains("must be the name of a theme")
        );
        // An empty name counts as not set.
        fs::write(&path, "theme = \"  \"\n").unwrap();
        assert_eq!(read(&path).unwrap().theme, None);
    }

    #[test]
    fn paths_become_full_paths() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("mine.toml");
        fs::write(&file, "name = \"mine\"\n").unwrap();
        assert_eq!(theme_reference(file.to_str().unwrap()), file.canonicalize().unwrap());
        assert_eq!(theme_reference("bbs"), PathBuf::from("bbs"));
    }
}
