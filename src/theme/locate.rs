//! Finding themes: own themes in the config folder, theme folders, files and the built-in
//! themes, and merging a theme with the ones it extends.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, bail};

use crate::{env::Env, font::FontSpec, frame::FrameSpec};

pub(super) const BUILTIN: &[(&str, &str)] = &[
    ("default", include_str!("../../themes/default.toml")),
    ("classic", include_str!("../../themes/classic.toml")),
    ("bbs", include_str!("../../themes/bbs.toml")),
    ("space", include_str!("../../themes/space.toml")),
    ("hacker", include_str!("../../themes/hacker.toml")),
    ("80s", include_str!("../../themes/80s.toml")),
    ("alien", include_str!("../../themes/alien.toml")),
    ("medieval", include_str!("../../themes/medieval.toml")),
    ("ghosts", include_str!("../../themes/ghosts.toml")),
    ("jungle", include_str!("../../themes/jungle.toml")),
    ("grid", include_str!("../../themes/grid.toml")),
    ("90s", include_str!("../../themes/90s.toml")),
    ("disco", include_str!("../../themes/disco.toml")),
];

/// Names of all themes that `load` can find, with where they come from.
pub fn available(env: &Env) -> Vec<String> {
    let mut themes: Vec<String> = BUILTIN.iter().map(|(name, _)| format!("{name}  (built-in)")).collect();
    if let Some(dir) = &env.themes_dir {
        if let Ok(entries) = fs::read_dir(dir) {
            let mut own: Vec<String> = entries
                .flatten()
                .map(|e| e.path())
                .filter_map(|p| {
                    if p.join(THEME_FILE).is_file() {
                        Some(format!("{}  ({}/)", p.file_name()?.to_string_lossy(), p.display()))
                    } else if p.extension().is_some_and(|x| x == "toml") {
                        Some(format!("{}  ({})", p.file_stem()?.to_string_lossy(), p.display()))
                    } else {
                        None
                    }
                })
                .collect();
            own.sort();
            themes.extend(own);
        }
    }
    themes
}

/// Reads a theme and everything it extends, merged into one TOML value.
pub(super) fn load_value(env: &Env, name: &str, depth: usize) -> Result<(toml::Value, Option<PathBuf>)> {
    if depth > 8 {
        bail!("theme 'extends' chain is too long (does a theme extend itself?)");
    }
    let (src, dir, is_root) = find(env, name)?;
    let mut value: toml::Value = toml::from_str(&src).with_context(|| format!("cannot parse theme '{name}'"))?;
    // Font paths are relative to the theme that names them, not to the one that extends it.
    absolutize_fonts(&mut value, dir.as_deref(), env.home.as_deref());
    if is_root {
        return Ok((value, dir));
    }
    let parent = value
        .get("extends")
        .and_then(|v| v.as_str())
        .unwrap_or("builtin:default")
        .to_string();
    let (mut merged, _) = load_value(env, &parent, depth + 1)?;
    merge(&mut merged, value);
    Ok((merged, dir))
}

/// A theme package's `theme.toml` merged with the built-in theme it extends. Font and
/// frame paths become `dir`/…; a package may only extend a built-in theme, so loading it
/// never looks at the disk.
pub(super) fn package_value(src: &str, dir: &Path) -> Result<toml::Value> {
    let mut value: toml::Value = toml::from_str(src).context("cannot parse theme.toml")?;
    absolutize_fonts(&mut value, Some(dir), None);
    let parent = value.get("extends").and_then(|v| v.as_str()).unwrap_or("default");
    let parent = parent.strip_prefix("builtin:").unwrap_or(parent);
    if !BUILTIN.iter().any(|(name, _)| *name == parent) {
        bail!("a theme package can only extend a built-in theme, not '{parent}'");
    }
    let (mut merged, _) = load_value(&Env::isolated(), &format!("builtin:{parent}"), 1)?;
    merge(&mut merged, value);
    Ok(merged)
}

/// Returns the theme source, the folder its font paths are relative to, and whether it is
/// the built-in default (which extends nothing).
fn find(env: &Env, name: &str) -> Result<(String, Option<PathBuf>, bool)> {
    if let Some(builtin_name) = name.strip_prefix("builtin:") {
        return builtin(env, builtin_name);
    }
    let path = Path::new(name);
    if path.is_file() {
        let src = fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
        return Ok((src, path.parent().map(Path::to_path_buf), false));
    }
    if path.join(THEME_FILE).is_file() {
        return read_folder(path);
    }
    if let Some(dir) = &env.themes_dir {
        // A theme folder (theme.toml plus its fonts) wins over a single file.
        if is_plain_name(name) && dir.join(name).join(THEME_FILE).is_file() {
            return read_folder(&dir.join(name));
        }
        let file = dir.join(format!("{name}.toml"));
        if file.is_file() {
            let src = fs::read_to_string(&file).with_context(|| format!("cannot read {}", file.display()))?;
            return Ok((src, Some(dir.clone()), false));
        }
    }
    builtin(env, name)
}

/// The theme file inside a theme folder.
pub const THEME_FILE: &str = "theme.toml";

fn read_folder(dir: &Path) -> Result<(String, Option<PathBuf>, bool)> {
    let file = dir.join(THEME_FILE);
    let src = fs::read_to_string(&file).with_context(|| format!("cannot read {}", file.display()))?;
    Ok((src, Some(dir.to_path_buf()), false))
}

/// A theme name without path separators, so it can't point outside the themes folder.
pub fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\'])
}

/// The theme's own settings with every theme it extends merged in, up to the first
/// built-in theme, which stays in `extends`. Font paths are absolute. Also returns the
/// folder the theme lives in. This is what `--export-theme` packs.
pub fn own_value(env: &Env, name: &str) -> Result<(toml::Value, Option<PathBuf>)> {
    let (_, dir, _) = find(env, name)?;
    if dir.is_none() {
        bail!("'{name}' is a built-in theme; it comes with themd and needs no export");
    }
    own_layers(env, name, 0)
}

fn own_layers(env: &Env, name: &str, depth: usize) -> Result<(toml::Value, Option<PathBuf>)> {
    if depth > 8 {
        bail!("theme 'extends' chain is too long (does a theme extend itself?)");
    }
    let (src, dir, _) = find(env, name)?;
    let mut value: toml::Value = toml::from_str(&src).with_context(|| format!("cannot parse theme '{name}'"))?;
    absolutize_fonts(&mut value, dir.as_deref(), env.home.as_deref());
    let parent = value
        .get("extends")
        .and_then(|v| v.as_str())
        .unwrap_or("builtin:default")
        .to_string();
    let (_, parent_dir, _) = find(env, &parent)?;
    let table = value.as_table_mut().context("a theme must be a TOML table")?;
    if parent_dir.is_none() {
        let builtin = parent.strip_prefix("builtin:").unwrap_or(&parent);
        table.insert("extends".into(), toml::Value::String(builtin.to_string()));
        return Ok((value, dir));
    }
    let (mut merged, _) = own_layers(env, &parent, depth + 1)?;
    let base_extends = merged.get("extends").cloned();
    merge(&mut merged, value);
    if let (Some(table), Some(extends)) = (merged.as_table_mut(), base_extends) {
        table.insert("extends".into(), extends);
    }
    Ok((merged, dir))
}

/// The font specs of all headings in a theme value, for reading or changing.
pub fn font_specs_mut(value: &mut toml::Value) -> impl Iterator<Item = &mut String> {
    value
        .get_mut("heading")
        .and_then(toml::Value::as_table_mut)
        .into_iter()
        .flat_map(|headings| headings.iter_mut())
        .filter_map(|(_, heading)| heading.get_mut("fonts").and_then(toml::Value::as_array_mut))
        .flat_map(|fonts| fonts.iter_mut())
        .filter_map(|font| match font {
            toml::Value::String(spec) => Some(spec),
            _ => None,
        })
}

/// The frame entries of a theme value, for reading or changing.
pub fn frame_specs_mut(value: &mut toml::Value) -> impl Iterator<Item = &mut String> {
    value
        .get_mut("frame")
        .and_then(|f| f.get_mut("frames"))
        .and_then(toml::Value::as_array_mut)
        .into_iter()
        .flat_map(|frames| frames.iter_mut())
        .filter_map(|frame| match frame {
            toml::Value::String(spec) => Some(spec),
            _ => None,
        })
}

/// Makes the font and frame paths in a theme value absolute: `~/` is the home folder, other
/// relative paths are relative to `dir`.
fn absolutize_fonts(value: &mut toml::Value, dir: Option<&Path>, home: Option<&Path>) {
    let full = |path: &str| -> Option<PathBuf> {
        match (path.strip_prefix("~/"), home, dir) {
            (Some(rest), Some(home), _) => Some(home.join(rest)),
            (None, _, Some(dir)) if Path::new(path).is_relative() => Some(dir.join(path)),
            _ => None,
        }
    };
    for spec in font_specs_mut(value) {
        // A spec that does not parse is reported when the theme is resolved.
        let Ok(mut parsed) = spec.parse::<FontSpec>() else {
            continue;
        };
        if let Some(full) = parsed.file().and_then(full) {
            parsed.set_file(full.display().to_string());
            *spec = parsed.to_string();
        }
    }
    for spec in frame_specs_mut(value) {
        if let FrameSpec::File(file) = FrameSpec::from(spec.as_str()) {
            if let Some(full) = full(&file) {
                *spec = full.display().to_string();
            }
        }
    }
}

fn builtin(env: &Env, name: &str) -> Result<(String, Option<PathBuf>, bool)> {
    BUILTIN
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(n, src)| (src.to_string(), None, *n == "default"))
        .ok_or_else(|| {
            let names: Vec<&str> = BUILTIN.iter().map(|(n, _)| *n).collect();
            let dir = env
                .themes_dir
                .as_ref()
                .map(|d| d.display().to_string())
                .unwrap_or_default();
            anyhow!(
                "theme '{name}' not found. Built-in themes: {}. Own themes go in {dir}",
                names.join(", ")
            )
        })
}

/// Deep-merges `over` into `base`: tables merge key by key, everything else is replaced.
fn merge(base: &mut toml::Value, over: toml::Value) {
    match (base, over) {
        (toml::Value::Table(base), toml::Value::Table(over)) => {
            for (key, value) in over {
                match base.get_mut(&key) {
                    Some(existing) => merge(existing, value),
                    None => {
                        base.insert(key, value);
                    }
                }
            }
        }
        (base, over) => *base = over,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An environment whose own themes live in a fresh folder.
    fn setup() -> (tempfile::TempDir, Env) {
        let dir = tempfile::tempdir().unwrap();
        let env = Env {
            home: Some(dir.path().to_path_buf()),
            themes_dir: Some(dir.path().join("themes")),
            ..Env::isolated()
        };
        fs::create_dir_all(dir.path().join("themes")).unwrap();
        (dir, env)
    }

    #[test]
    fn theme_folder_wins_over_file_and_builtin() {
        let (dir, env) = setup();
        let themes = dir.path().join("themes");
        fs::write(themes.join("bbs.toml"), "name = \"file\"\n").unwrap();
        let (src, found, _) = find(&env, "bbs").unwrap();
        assert!(src.contains("\"file\""), "an own theme shadows the built-in one");
        assert_eq!(found.as_deref(), Some(themes.as_path()));

        fs::create_dir_all(themes.join("bbs")).unwrap();
        fs::write(themes.join("bbs").join(THEME_FILE), "name = \"folder\"\n").unwrap();
        let (src, found, _) = find(&env, "bbs").unwrap();
        assert!(src.contains("\"folder\""));
        assert_eq!(found, Some(themes.join("bbs")));

        let names = available(&env);
        assert!(
            names.iter().any(|n| n.starts_with("bbs  (") && n.ends_with("/)")),
            "{names:?}"
        );
    }

    #[test]
    fn names_with_paths_do_not_reach_into_the_themes_folder() {
        let (_dir, env) = setup();
        assert!(!is_plain_name("../x") && !is_plain_name(".hidden") && !is_plain_name(""));
        assert!(find(&env, "../etc").is_err());
    }

    #[test]
    fn font_paths_are_made_absolute() {
        let mut value: toml::Value = toml::from_str(
            "[heading.h1]\nfonts = [\"tdf:fonts/a.tdf#2\", \"tdf:~/b.tdf\", \"tdf:/abs/c.tdf\", \"tdf:builtin\"]\n\
             [frame]\nframes = [\"art/f.toml\", \"skulls\"]\n",
        )
        .unwrap();
        absolutize_fonts(&mut value, Some(Path::new("/themes/t")), Some(Path::new("/home/me")));
        let fonts: Vec<&str> = value["heading"]["h1"]["fonts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(
            fonts,
            [
                "tdf:/themes/t/fonts/a.tdf#2",
                "tdf:/home/me/b.tdf",
                "tdf:/abs/c.tdf",
                "tdf:builtin"
            ]
        );
        assert_eq!(value["frame"]["frames"][0].as_str(), Some("/themes/t/art/f.toml"));
        assert_eq!(value["frame"]["frames"][1].as_str(), Some("skulls"));
    }

    #[test]
    fn extends_loops_are_caught() {
        let (dir, env) = setup();
        let themes = dir.path().join("themes");
        fs::write(themes.join("a.toml"), "extends = \"b\"\n").unwrap();
        fs::write(themes.join("b.toml"), "extends = \"a\"\n").unwrap();
        let err = load_value(&env, "a", 0).unwrap_err().to_string();
        assert!(err.contains("too long"), "{err}");
    }

    #[test]
    fn own_value_merges_own_layers_and_keeps_the_builtin_parent() {
        let (dir, env) = setup();
        let themes = dir.path().join("themes");
        fs::write(themes.join("base.toml"), "extends = \"bbs\"\nmax_width = 90\n").unwrap();
        fs::write(themes.join("top.toml"), "extends = \"base\"\nmargin = 3\n").unwrap();
        let (value, _) = own_value(&env, "top").unwrap();
        assert_eq!(value["extends"].as_str(), Some("bbs"));
        assert_eq!(value["max_width"].as_integer(), Some(90));
        assert_eq!(value["margin"].as_integer(), Some(3));
        let err = own_value(&env, "bbs").unwrap_err().to_string();
        assert!(err.contains("built-in"), "built-in themes need no export: {err}");
    }
}
