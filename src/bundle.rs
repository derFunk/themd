//! Theme packages: a theme folder with its fonts, packed as a `.themd` file (tar.gz) to
//! share online and install with `themd --install-theme`.
//!
//! A package holds one folder:
//!
//! ```text
//! acid/
//!   theme.toml        font paths relative to this folder, e.g. "tdf:fonts/acid3dx.tdf#4"
//!   fonts/acid3dx.tdf
//!   README.md, LICENSE, CREDITS.md  (optional)
//! ```
//!
//! Installing never runs anything from a package: themd only accepts theme, font and text
//! files, refuses links and paths that leave the folder, limits sizes, and loads the theme
//! once before putting it in place.

use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde::{Deserialize, Serialize};

use crate::{
    env::Env,
    files::Memory,
    font::FontSpec,
    frame::FrameSpec,
    theme::{self, THEME_FILE, Theme},
};

pub const EXTENSION: &str = "themd";

/// The package format this themd writes and the newest it reads. `theme.toml` records it
/// as `format`; raise it when a package would need a newer themd to load.
pub const FORMAT: u32 = 1;

const MAX_FILES: usize = 300;
const MAX_FILE_BYTES: u64 = 4 << 20;
const MAX_TOTAL_BYTES: u64 = 40 << 20;
/// Files and folders together.
const MAX_ENTRIES: usize = 2 * MAX_FILES;

/// What `export` packed.
pub struct Exported {
    pub path: PathBuf,
    pub fonts: Vec<String>,
    /// Bundled fonts whose `[[fonts]]` entry has no licence yet.
    pub unlicensed: Vec<String>,
}

/// Packs a theme and the font files it uses into `<name>.themd`.
pub fn export(env: &Env, name: &str, output: Option<&Path>, force: bool) -> Result<Exported> {
    let (mut value, dir) = theme::own_value(env, name)?;
    let slug = slug(value.get("name").and_then(|v| v.as_str()).unwrap_or(name));
    if slug.is_empty() {
        bail!("the theme needs a 'name' made of letters, digits, '-' or '_'");
    }
    let table = value.as_table_mut().context("a theme must be a TOML table")?;
    table.insert("name".into(), slug.clone().into());
    table.insert("format".into(), i64::from(FORMAT).into());

    // Copy each font file into fonts/ and point the theme at the copy.
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut by_source: BTreeMap<String, String> = BTreeMap::new();
    let mut fonts = Vec::new();
    for spec in theme::font_specs_mut(&mut value) {
        let mut parsed: FontSpec = spec.parse()?;
        let Some(path) = parsed.file().map(str::to_string) else {
            continue;
        };
        let packed = if let Some(packed) = by_source.get(&path) {
            packed.clone()
        } else {
            let bytes = fs::read(&path).with_context(|| format!("cannot read font {path}"))?;
            let packed = unique_name(&files, "fonts", &path);
            files.insert(packed.clone(), bytes);
            by_source.insert(path.clone(), packed.clone());
            fonts.push(packed.clone());
            packed
        };
        parsed.set_file(packed);
        *spec = parsed.to_string();
    }

    let mut unlicensed = update_credits(&mut value, &by_source);

    // Frames: copy each frame .toml, and the ANSI file it draws from, into frames/.
    let mut frame_sources: BTreeMap<String, String> = BTreeMap::new();
    for spec in theme::frame_specs_mut(&mut value) {
        let FrameSpec::File(path) = FrameSpec::from(spec.as_str()) else {
            continue;
        };
        if let Some(packed) = frame_sources.get(&path) {
            spec.clone_from(packed);
            continue;
        }
        let src = fs::read_to_string(&path).with_context(|| format!("cannot read frame {path}"))?;
        let mut frame: toml::Value = toml::from_str(&src).with_context(|| format!("cannot parse frame {path}"))?;
        let licensed = frame
            .get("license")
            .and_then(|l| l.as_str())
            .is_some_and(|l| !l.is_empty() && l != "unknown");
        let art_file = frame.get("file").and_then(|f| f.as_str()).map(str::to_string);
        let bytes = match art_file {
            // Keep the file as written (with its comments) unless a path in it changes.
            None => src.into_bytes(),
            Some(file) => {
                let art = Path::new(&path).parent().unwrap_or(Path::new("")).join(&file);
                let art_bytes = fs::read(&art).with_context(|| format!("cannot read {}", art.display()))?;
                let art_packed = unique_name(&files, "frames", &art.to_string_lossy());
                files.insert(art_packed.clone(), art_bytes);
                let relative = art_packed.trim_start_matches("frames/").to_string();
                frame
                    .as_table_mut()
                    .context("a frame must be a TOML table")?
                    .insert("file".into(), relative.into());
                toml::to_string_pretty(&frame)?.into_bytes()
            }
        };
        let packed = unique_name(&files, "frames", &path);
        files.insert(packed.clone(), bytes);
        if !licensed {
            unlicensed.push(packed.clone());
        }
        frame_sources.insert(path, packed.clone());
        *spec = packed;
    }

    let mut text = String::from(
        "# Packed by themd --export-theme. Font paths are relative to this folder.\n\
         # Please fill in author, source and licence for every font in [[fonts]] (and in each
         # frame file) before sharing.\n\n",
    );
    text.push_str(&toml::to_string_pretty(&value).context("cannot write theme.toml")?);
    files.insert(THEME_FILE.into(), text.into_bytes());

    // README, LICENSE and friends from a theme folder travel along.
    if let Some(dir) = dir.filter(|d| d.join(THEME_FILE).is_file()) {
        for entry in fs::read_dir(&dir)
            .with_context(|| format!("cannot read {}", dir.display()))?
            .flatten()
        {
            let file_name = entry.file_name().to_string_lossy().to_string();
            if entry.path().is_file() && is_doc(&file_name) {
                files.insert(file_name, fs::read(entry.path())?);
            }
        }
    }

    let path = output.map_or_else(|| PathBuf::from(format!("{slug}.{EXTENSION}")), Path::to_path_buf);
    if path.exists() && !force {
        bail!("{} already exists (use --force to replace it)", path.display());
    }
    write_archive(&path, &slug, &files)?;
    Ok(Exported {
        path,
        fonts,
        unlicensed,
    })
}

/// Makes sure every bundled font has a `[[fonts]]` entry, and points existing entries at
/// the packed file. Returns the fonts that still have no licence.
fn update_credits(value: &mut toml::Value, by_source: &BTreeMap<String, String>) -> Vec<String> {
    let mut credits: Vec<toml::Table> = value
        .get("fonts")
        .and_then(|v| v.as_array())
        .map(|list| list.iter().filter_map(|c| c.as_table().cloned()).collect())
        .unwrap_or_default();
    let base = |p: &str| {
        Path::new(p)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default()
    };

    for (source, packed) in by_source {
        let existing = credits.iter_mut().find(|c| {
            c.get("file")
                .and_then(|f| f.as_str())
                .is_some_and(|f| f == packed || base(f) == base(source))
        });
        if let Some(credit) = existing {
            credit.insert("file".into(), packed.clone().into());
        } else {
            let mut credit = toml::Table::new();
            credit.insert("file".into(), packed.clone().into());
            credit.insert("author".into(), "".into());
            credit.insert("source".into(), "".into());
            credit.insert("license".into(), "unknown".into());
            credits.push(credit);
        }
    }

    let unlicensed = credits
        .iter()
        .filter(|c| {
            c.get("license")
                .and_then(|l| l.as_str())
                .is_none_or(|l| l.is_empty() || l == "unknown")
        })
        .filter_map(|c| c.get("file").and_then(|f| f.as_str()).map(str::to_string))
        .collect();
    if let Some(table) = value.as_table_mut() {
        if credits.is_empty() {
            table.remove("fonts");
        } else {
            table.insert(
                "fonts".into(),
                toml::Value::Array(credits.into_iter().map(toml::Value::Table).collect()),
            );
        }
    }
    unlicensed
}

/// `<folder>/<file name>`, with a number added if another file already has that name.
fn unique_name(files: &BTreeMap<String, Vec<u8>>, folder: &str, source: &str) -> String {
    let path = Path::new(source);
    let stem = path
        .file_stem()
        .map(|s| slug(&s.to_string_lossy()))
        .filter(|s| !s.is_empty());
    let stem = stem.unwrap_or_else(|| "font".into());
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    // One more candidate than there are files, so one of them is always free.
    (1..=files.len() + 1)
        .map(|n| {
            if n == 1 {
                format!("{folder}/{stem}.{ext}")
            } else {
                format!("{folder}/{stem}-{n}.{ext}")
            }
        })
        .find(|name| !files.contains_key(name))
        .expect("an unused name")
}

fn write_archive(path: &Path, folder: &str, files: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    let out = fs::File::create(path).with_context(|| format!("cannot create {}", path.display()))?;
    let mut tar = tar::Builder::new(GzEncoder::new(out, Compression::best()));
    for (name, bytes) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(0);
        header.set_cksum();
        tar.append_data(&mut header, format!("{folder}/{name}"), bytes.as_slice())?;
    }
    tar.into_inner()?.finish()?;
    Ok(())
}

/// A checked theme package, held in memory.
#[derive(Clone, Debug)]
pub struct Package {
    /// The package's folder, which is also the theme's name.
    pub name: String,
    /// The files by their path inside the folder: `theme.toml`, `fonts/acid.tdf`, …
    pub files: BTreeMap<String, Vec<u8>>,
    pub info: Info,
}

/// What a package says about itself, for listing it (e.g. in a theme gallery).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Info {
    /// The format version it was packed with; 0 for packages from before versions.
    pub format: u32,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub license: String,
    /// The built-in theme it builds on.
    pub extends: Option<String>,
    /// Who made each bundled font, and its licence.
    pub fonts: Vec<Credit>,
    /// The same for each bundled frame (filled in from the frame files).
    #[serde(skip_deserializing)]
    pub frames: Vec<Credit>,
}

/// Author, source and licence of a font or frame in a package.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Credit {
    pub file: String,
    pub name: String,
    pub author: String,
    pub source: String,
    pub license: String,
}

impl Credit {
    /// Whether a licence is recorded.
    pub fn is_licensed(&self) -> bool {
        !self.license.is_empty() && self.license != "unknown"
    }
}

impl Package {
    /// The files in memory, and the folder they are in.
    pub fn memory(&self) -> (Memory, PathBuf) {
        let dir = Path::new("/").join(&self.name);
        let mut memory = Memory::default();
        for (name, bytes) in &self.files {
            memory.insert(dir.join(name), bytes.clone());
        }
        (memory, dir)
    }

    /// Loads the package's theme, without touching the disk.
    pub fn theme(&self, ascii: bool) -> Result<Theme> {
        let (memory, dir) = self.memory();
        theme::load_package(&memory, &dir, ascii)
    }
}

/// Reads and checks a `.themd` package. Nothing in it runs and nothing is written: only
/// theme, font, frame and text files are accepted, paths must stay inside one folder,
/// sizes are limited, text must be plain UTF-8, and the theme must load from the package
/// alone.
pub fn read(bytes: &[u8]) -> Result<Package> {
    let not_package = || "not a themd theme package (a .tar.gz file)";
    if bytes.len() as u64 > MAX_TOTAL_BYTES {
        bail!("the package is too large");
    }
    // Stop reading at the size limit, so a small file cannot unpack into gigabytes.
    let limited = GzDecoder::new(bytes).take(MAX_TOTAL_BYTES + MAX_ENTRIES as u64 * 1024);
    let mut archive = tar::Archive::new(limited);

    let mut folder: Option<String> = None;
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut total = 0u64;
    for (count, entry) in archive.entries().context(not_package())?.enumerate() {
        let mut entry = entry.context(not_package())?;
        if count >= MAX_ENTRIES {
            bail!("the package has too many entries");
        }
        let kind = entry.header().entry_type();
        let path = entry.path().context(not_package())?.into_owned();
        if kind.is_dir() {
            continue;
        }
        if !kind.is_file() {
            bail!("the package contains a link or special file ({})", path.display());
        }
        let parts =
            safe_parts(&path).with_context(|| format!("the package contains an unsafe path: {}", path.display()))?;
        let (top, rest) = parts.split_first().context(not_package())?;
        match &folder {
            None => folder = Some(top.clone()),
            Some(f) if f != top => bail!("the package holds more than one folder ({f}, {top})"),
            _ => {}
        }
        let name = rest.join("/");
        if rest.len() > 2 || !allowed(&name) {
            bail!(
                "the package contains '{}': only theme.toml, .tdf/.flf fonts, frames and text files are allowed",
                path.display()
            );
        }
        let size = entry.header().size().context(not_package())?;
        total += size;
        if size > MAX_FILE_BYTES || total > MAX_TOTAL_BYTES || files.len() >= MAX_FILES {
            bail!("the package is too large");
        }
        let mut data = Vec::with_capacity(usize::try_from(size).unwrap_or(0));
        entry
            .by_ref()
            .take(MAX_FILE_BYTES + 1)
            .read_to_end(&mut data)
            .context(not_package())?;
        if data.len() as u64 != size {
            bail!("{} is cut short", path.display());
        }
        check_text(&name, &data).with_context(|| format!("{} in the package", path.display()))?;
        if files.insert(name, data).is_some() {
            bail!("the package contains {} twice", path.display());
        }
    }

    let name = folder.context(not_package())?;
    if !theme::is_plain_name(&name) || slug(&name) != name {
        bail!("bad theme folder name '{name}' in the package");
    }
    let theme_toml = files
        .get(THEME_FILE)
        .with_context(|| format!("the package has no {name}/{THEME_FILE}"))?;
    let value: toml::Value = toml::from_str(std::str::from_utf8(theme_toml)?).context("cannot parse theme.toml")?;
    let mut info: Info = value.try_into().context("invalid theme.toml")?;
    if info.format > FORMAT {
        bail!(
            "the package uses format {} but this themd reads up to format {FORMAT}; update themd",
            info.format
        );
    }
    info.frames = frame_credits(&files);

    let package = Package { name, files, info };
    package.theme(false).context("the theme in the package does not load")?;
    Ok(package)
}

/// Credits from the frame files: their `license`, `author` and `source`.
fn frame_credits(files: &BTreeMap<String, Vec<u8>>) -> Vec<Credit> {
    files
        .iter()
        .filter(|(name, _)| name.starts_with("frames/") && crate::font::has_extension(name, "toml"))
        .map(|(name, bytes)| {
            let mut credit: Credit = std::str::from_utf8(bytes)
                .ok()
                .and_then(|src| toml::from_str(src).ok())
                .unwrap_or_default();
            credit.file.clone_from(name);
            credit
        })
        .collect()
}

/// Theme and text files must be UTF-8 without control characters (no escape codes that a
/// terminal would act on when someone prints a README). Fonts and ANSI art are binary.
fn check_text(name: &str, data: &[u8]) -> Result<()> {
    let is_text =
        name == THEME_FILE || is_doc(name) || (name.starts_with("frames/") && crate::font::has_extension(name, "toml"));
    if !is_text {
        return Ok(());
    }
    let text = std::str::from_utf8(data).context("not UTF-8 text")?;
    if let Some(c) = text
        .chars()
        .find(|&c| c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\u{c}'))
    {
        bail!("contains the control character U+{:04X}", u32::from(c));
    }
    Ok(())
}

/// Installs a `.themd` package into `themes_dir`. Returns the theme name and its folder.
pub fn install(package: &Path, themes_dir: &Path, force: bool) -> Result<(String, PathBuf)> {
    let bytes = fs::read(package).with_context(|| format!("cannot open {}", package.display()))?;
    let Package { name, files, .. } = read(&bytes).with_context(|| format!("cannot install {}", package.display()))?;

    let target = themes_dir.join(&name);
    if target.exists() && !force {
        bail!(
            "theme '{name}' is already installed in {} (use --force to replace it)",
            target.display()
        );
    }

    // Unpack next to the target, then swap it in.
    fs::create_dir_all(themes_dir).with_context(|| format!("cannot create {}", themes_dir.display()))?;
    let staging = themes_dir.join(format!(".installing-{name}-{}", std::process::id()));
    let result = (|| -> Result<()> {
        for (rest, bytes) in &files {
            let path = staging.join(rest);
            fs::create_dir_all(path.parent().expect("inside staging"))?;
            fs::write(&path, bytes).with_context(|| format!("cannot write {}", path.display()))?;
        }
        if target.exists() {
            fs::remove_dir_all(&target).with_context(|| format!("cannot replace {}", target.display()))?;
        }
        fs::rename(&staging, &target).with_context(|| format!("cannot move the theme to {}", target.display()))?;
        Ok(())
    })();
    if result.is_err() {
        fs::remove_dir_all(&staging).ok();
    }
    result?;
    Ok((name, target))
}

/// The path's parts if it only goes down: no `..`, no root, no hidden names.
fn safe_parts(path: &Path) -> Option<Vec<String>> {
    path.components()
        .map(|c| match c {
            Component::Normal(part) => {
                let part = part.to_str()?;
                (!part.starts_with('.') && !part.is_empty()).then(|| part.to_string())
            }
            _ => None,
        })
        .collect()
}

/// Files a package may hold, relative to its folder.
fn allowed(name: &str) -> bool {
    if name == THEME_FILE || is_doc(name) {
        return true;
    }
    let (file, extensions): (&str, &[&str]) = if let Some(font) = name.strip_prefix("fonts/") {
        (font, &[".tdf", ".flf", ".tlf"])
    } else if let Some(frame) = name.strip_prefix("frames/") {
        (frame, &[".toml", ".ans", ".asc", ".diz", ".nfo", ".txt"])
    } else {
        return false;
    };
    let lower = file.to_ascii_lowercase();
    !file.contains('/') && extensions.iter().any(|ext| lower.ends_with(ext))
}

fn is_doc(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    !name.contains('/')
        && (["README", "LICENSE", "LICENCE", "COPYING", "CREDITS", "NOTICE"]
            .iter()
            .any(|p| upper.starts_with(p))
            || crate::font::has_extension(name, "md")
            || crate::font::has_extension(name, "txt"))
}

/// Lower-case letters, digits, '-' and '_'; everything else becomes '-'.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn export_then_install_round_trip() {
        let src = temp();
        let src = src.path();
        fs::copy("fonts/themd.tdf", src.join("My Font.tdf")).unwrap();
        fs::create_dir_all(src.join("art")).unwrap();
        fs::write(
            src.join("art/box.ans"),
            b"\x1b[1;34m\xc9\xcd\xbb\r\n\xba \xba\r\n\xc8\xcd\xbc",
        )
        .unwrap();
        fs::write(
            src.join("art/box.toml"),
            "file = \"box.ans\"\nleft = 1\nright = 1\ntop = 1\nbottom = 1\nmin_text_width = 5\nlicense = \"CC0-1.0\"\n",
        )
        .unwrap();
        fs::write(
            src.join("cool.toml"),
            "name = \"Cool Theme\"\nextends = \"bbs\"\n[heading.h1]\nfonts = [\"tdf:My Font.tdf#0\", \"bitmap:half\"]\n\
             [frame]\nframes = [\"art/box.toml\", \"skulls\"]\n",
        )
        .unwrap();

        let out = src.join("cool.themd");
        let exported = export(
            &Env::isolated(),
            src.join("cool.toml").to_str().unwrap(),
            Some(&out),
            false,
        )
        .unwrap();
        assert_eq!(exported.fonts, ["fonts/my-font.tdf"]);
        assert_eq!(exported.unlicensed, ["fonts/my-font.tdf"]);
        assert!(
            export(
                &Env::isolated(),
                src.join("cool.toml").to_str().unwrap(),
                Some(&out),
                false
            )
            .is_err(),
            "no silent overwrite"
        );

        let themes = temp();
        let themes = themes.path();
        let (name, dir) = install(&out, themes, false).unwrap();
        assert_eq!(name, "cool-theme");
        let toml = fs::read_to_string(dir.join(THEME_FILE)).unwrap();
        assert!(toml.contains("tdf:fonts/my-font.tdf#0"), "{toml}");
        assert!(toml.contains("extends = \"bbs\""), "{toml}");
        assert!(toml.contains("\"frames/box.toml\""), "{toml}");
        assert!(dir.join("frames/box.ans").is_file());
        assert!(install(&out, themes, false).is_err(), "needs --force to replace");
        install(&out, themes, true).unwrap();

        // The installed theme loads by path and draws with the bundled font.
        let theme = theme::load(&Env::isolated(), dir.to_str().unwrap(), false).unwrap();
        assert_eq!(theme.name, "cool-theme");
        assert!(theme.headings[0].fonts[0].render("Hi").is_some());
        assert_eq!(theme.frames.len(), 2, "the bundled frame and the built-in one");
    }

    fn package(entries: &[(&str, &[u8])]) -> (tempfile::TempDir, PathBuf) {
        let dir = temp();
        let path = dir.path().join("bad.themd");
        let mut tar = tar::Builder::new(GzEncoder::new(fs::File::create(&path).unwrap(), Compression::fast()));
        for (name, bytes) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o644);
            // set_path refuses "..", so write the name bytes directly like a hostile tool would.
            header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
            header.set_cksum();
            tar.append(&header, *bytes).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap();
        (dir, path)
    }

    #[test]
    fn install_refuses_unsafe_packages() {
        let themes = temp();
        let themes = themes.path();
        let theme_toml: &[u8] = b"name = \"x\"\n";
        for entries in [
            vec![("x/theme.toml", theme_toml), ("x/../../evil.toml", theme_toml)],
            vec![("x/theme.toml", theme_toml), ("x/run.sh", b"rm -rf ~" as &[u8])],
            vec![("x/theme.toml", theme_toml), ("y/theme.toml", theme_toml)],
            vec![("x/fonts/a.tdf", b"" as &[u8])],
        ] {
            let (_dir, path) = package(&entries);
            assert!(install(&path, themes, false).is_err(), "{entries:?}");
        }
        assert!(fs::read_dir(themes).unwrap().next().is_none(), "nothing left behind");
    }

    fn read_entries(entries: &[(&str, &[u8])]) -> Result<Package> {
        let (_dir, path) = package(entries);
        read(&fs::read(path).unwrap())
    }

    #[test]
    fn read_gives_info_and_a_theme() {
        let tdf = fs::read("fonts/themd.tdf").unwrap();
        let toml: &[u8] = br#"format = 1
name = "x"
author = "Me"
extends = "bbs"
[[fonts]]
file = "fonts/a.tdf"
license = "CC0-1.0"
[heading.h1]
fonts = ["tdf:fonts/a.tdf#0"]
[frame]
frames = ["frames/f.toml"]
"#;
        let frame: &[u8] =
            b"art = '''\n+-+\n| |\n+-+\n'''\nleft = 1\nright = 1\ntop = 1\nbottom = 1\nauthor = \"Me\"\n";
        let package = read_entries(&[
            ("x/theme.toml", toml),
            ("x/fonts/a.tdf", &tdf),
            ("x/frames/f.toml", frame),
            ("x/README.md", b"# x\n\x0c\n"),
        ])
        .unwrap();
        assert_eq!(package.name, "x");
        assert_eq!(package.info.format, 1);
        assert_eq!(package.info.author, "Me");
        assert_eq!(package.info.extends.as_deref(), Some("bbs"));
        assert!(package.info.fonts[0].is_licensed());
        assert_eq!(package.info.frames[0].file, "frames/f.toml");
        assert!(!package.info.frames[0].is_licensed());
        let theme = package.theme(false).unwrap();
        assert!(theme.headings[0].fonts[0].render("Hi").is_some());
        assert_eq!(theme.frames.len(), 1);
    }

    #[test]
    fn read_refuses_packages_that_reach_outside() {
        let cases: [(&str, &[u8]); 5] = [
            (
                "absolute font path",
                b"name = \"x\"\n[heading.h1]\nfonts = [\"tdf:/etc/fonts/a.tdf\"]\n",
            ),
            (
                "font outside the folder",
                b"name = \"x\"\n[heading.h1]\nfonts = [\"figlet:../a.flf\"]\n",
            ),
            ("own theme as parent", b"name = \"x\"\nextends = \"../mine\"\n"),
            ("newer format", b"format = 99\nname = \"x\"\n"),
            ("escape code", b"name = \"x\x1b[2J\"\n"),
        ];
        for (what, toml) in cases {
            assert!(read_entries(&[("x/theme.toml", toml)]).is_err(), "{what}");
        }
        let err = read_entries(&[("x/theme.toml", b"format = 99\n")]).unwrap_err();
        assert!(format!("{err:#}").contains("update themd"), "{err:#}");
        let readme = read_entries(&[
            ("x/theme.toml", b"name = \"x\"\n"),
            ("x/README.md", b"hi \x1b]52;c;aGk=\x07"),
        ]);
        assert!(readme.is_err(), "terminal escape codes in a README");
        assert!(read(b"not a package").is_err());
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("ACID 3D Red!"), "acid-3d-red");
        assert_eq!(slug("  my_theme "), "my_theme");
    }
}
