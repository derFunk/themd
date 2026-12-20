use themd::{ansi, bundle, config, env::Env, export, markdown, preview, render, theme, viewer};

use std::{
    fs,
    io::{self, IsTerminal, Read, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Format {
    /// Text with ANSI colour codes
    Ansi,
    /// A <pre> block with inline styles
    Html,
    /// A picture, like a screenshot of the terminal
    Svg,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum ColorMode {
    Auto,
    Always,
    Never,
}

/// Markdown viewer for the terminal with big BBS-style headings.
#[derive(Parser)]
#[command(name = "themd", version)]
struct Cli {
    /// Markdown file to show. Leave out or use "-" to read from stdin.
    file: Option<PathBuf>,

    /// Theme: a built-in name, a theme in ~/.config/themd/themes, or a path to a .toml file
    /// or theme folder. Without it: THEMD_THEME, else the default set with --set-default,
    /// else "default"
    #[allow(clippy::doc_markdown)] // the comment is the --help text
    #[arg(short, long, env = "THEMD_THEME")]
    theme: Option<String>,

    /// Make THEME the default theme (saved in ~/.config/themd/config.toml), and exit
    #[arg(long, value_name = "THEME", conflicts_with_all = ["install_theme", "export_theme", "check_theme"])]
    set_default: Option<String>,

    /// Print the rendered document instead of opening the viewer
    /// (automatic when the output is not a terminal)
    #[arg(short, long)]
    print: bool,

    /// Width in columns for --print (default: terminal width, or 80)
    #[arg(short, long)]
    width: Option<u16>,

    /// Only use ASCII characters (automatic when the locale is not UTF-8)
    #[arg(long)]
    ascii: bool,

    /// Leave out the theme's decorative frame (press F in the viewer to switch it)
    #[arg(long, env = "THEMD_NO_FRAME", value_parser = clap::builder::FalseyValueParser::new())]
    no_frame: bool,

    /// Print as ANSI text, HTML or SVG (html and svg imply --print and need no terminal)
    #[arg(long, value_enum, default_value_t = Format::Ansi)]
    format: Format,

    /// Show a demo document with every kind of element instead of a file, to try a theme
    #[arg(long, conflicts_with = "file")]
    demo: bool,

    /// When to use colours. "auto" respects `NO_COLOR`.
    #[arg(long, value_enum, default_value_t = ColorMode::Auto)]
    color: ColorMode,

    /// List the available themes and exit
    #[arg(long)]
    list_themes: bool,

    /// Show a sample of every font in a .tdf or .flf file (or of a font spec such as
    /// "bitmap:half" or "tdf:builtin") and exit
    #[arg(long, value_name = "FONT")]
    fonts: Option<String>,

    /// Text for --fonts
    #[arg(long, value_name = "TEXT", default_value = "Hello BBS 123")]
    sample: String,

    /// Pack a theme and the font files it uses into a .themd file to share, and exit
    #[arg(long, value_name = "THEME", conflicts_with = "install_theme")]
    export_theme: Option<String>,

    /// Install a .themd theme package into ~/.config/themd/themes, and exit
    #[arg(long, value_name = "FILE")]
    install_theme: Option<PathBuf>,

    /// Where --export-theme writes the package (default: NAME.themd)
    #[arg(short, long, value_name = "FILE", requires = "export_theme")]
    output: Option<PathBuf>,

    /// Check a .themd theme package without installing it, show what it holds, and exit
    #[arg(long, value_name = "FILE", conflicts_with_all = ["install_theme", "export_theme"])]
    check_theme: Option<PathBuf>,

    /// Upload a theme to the gallery on themd.sh, and exit. THEME is a .themd file, or a theme
    /// that is packed first like with --export-theme. Needs an API token from
    /// https://themd.sh/settings in THEMD_TOKEN, and a version in theme.toml that is higher
    /// than the last published one
    #[cfg(feature = "publish")]
    #[allow(clippy::doc_markdown)] // the comment is the --help text
    #[arg(long, value_name = "THEME", conflicts_with_all = ["install_theme", "export_theme", "check_theme", "set_default"])]
    publish: Option<String>,

    /// Let --export-theme and --install-theme replace an existing file or theme
    #[arg(long)]
    force: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let env = Env::from_process();
    if cli.list_themes {
        for name in theme::available(&env) {
            println!("{name}");
        }
        return Ok(());
    }

    if let Some(name) = &cli.set_default {
        return set_default(&env, name);
    }
    #[cfg(feature = "publish")]
    if let Some(name) = &cli.publish {
        return publish(&env, name);
    }
    if let Some(package) = &cli.check_theme {
        return check_theme(package);
    }
    if let Some(name) = &cli.export_theme {
        return export_theme(&env, name, cli.output.as_deref(), cli.force);
    }
    if let Some(package) = &cli.install_theme {
        let dir = env
            .themes_dir
            .clone()
            .context("cannot find the config folder: set HOME or XDG_CONFIG_HOME")?;
        let (name, path) = bundle::install(package, &dir, cli.force)?;
        println!("Installed theme '{name}' in {}", path.display());
        println!("Use it with: themd -t {name} FILE.md");
        return Ok(());
    }

    let (theme_name, saved_in) = theme_name(&cli, &env)?;
    let theme = theme::load(&env, &theme_name, cli.ascii || !env.utf8).with_context(|| match &saved_in {
        // A theme deleted after --set-default: say where the name comes from.
        Some(path) => format!(
            "cannot load the default theme '{theme_name}' from {}. Pick another one with themd --set-default NAME",
            path.display()
        ),
        None => format!("cannot load theme '{theme_name}'"),
    })?;
    let stdout_is_terminal = io::stdout().is_terminal();
    let no_color = env.no_color;

    if let Some(fonts) = &cli.fonts {
        let lines = preview::fonts(
            fonts,
            &cli.sample,
            &theme,
            print_width(&cli, &theme, stdout_is_terminal, true),
        )?;
        return write_out(&lines, print_color(cli.color, stdout_is_terminal, no_color));
    }

    let (title, path, src) = if cli.demo {
        ("demo".into(), None, preview::DEMO.to_string())
    } else {
        read_input(cli.file.as_ref())?
    };
    let doc = markdown::parse(&src);

    if !cli.print && cli.format == Format::Ansi && stdout_is_terminal {
        let color = match cli.color {
            ColorMode::Always => true,
            ColorMode::Never => false,
            ColorMode::Auto => !no_color,
        };
        return viewer::App::new(title, path, doc, theme, color, !cli.no_frame).run();
    }

    // --width is the exact width; otherwise the terminal width, with the text capped at
    // the theme's max_width.
    let (available, max_width) = match cli.width {
        Some(width) => (usize::from(width), 0),
        None => (
            print_width(&cli, &theme, stdout_is_terminal, false),
            usize::from(theme.max_width),
        ),
    };
    let (mut rendered, _) = render::render_page(&doc, &theme, available, max_width, !cli.no_frame);
    let options = export::Options::default();
    match cli.format {
        Format::Ansi => write_out(&rendered.lines, print_color(cli.color, stdout_is_terminal, no_color)),
        Format::Html | Format::Svg => {
            if cli.color == ColorMode::Never {
                render::strip_colors(&mut rendered.lines);
            }
            let text = if cli.format == Format::Html {
                export::html(&rendered.lines, &options) + "\n"
            } else {
                export::svg(&rendered.lines, &options)
            };
            io::stdout().lock().write_all(text.as_bytes()).or_else(|e| {
                if e.kind() == io::ErrorKind::BrokenPipe {
                    Ok(())
                } else {
                    Err(e.into())
                }
            })
        }
    }
}

/// `-t` or `THEMD_THEME`, else the default from config.toml, else "default". Also returns
/// the config file when the name comes from there.
fn theme_name(cli: &Cli, env: &Env) -> Result<(String, Option<PathBuf>)> {
    // An empty THEMD_THEME counts as not set.
    if let Some(name) = cli.theme.as_deref().filter(|n| !n.trim().is_empty()) {
        return Ok((name.to_string(), None));
    }
    if let Some(path) = &env.config_file
        && let Some(name) = config::read(path)?.theme
    {
        return Ok((name, Some(path.clone())));
    }
    Ok(("default".into(), None))
}

fn set_default(env: &Env, name: &str) -> Result<()> {
    let path = env
        .config_file
        .clone()
        .context("cannot find the config folder: set HOME or XDG_CONFIG_HOME")?;
    let reference = config::theme_reference(name);
    let reference = reference.to_string_lossy();
    // Only a theme that loads becomes the default.
    theme::load(env, &reference, false).with_context(|| format!("'{name}' cannot be the default theme"))?;
    config::set_theme(&path, &reference)?;
    println!("Default theme is now '{reference}' (saved in {}).", path.display());
    if std::env::var_os("THEMD_THEME").is_some_and(|v| !v.is_empty()) {
        eprintln!("Note: THEMD_THEME is set in your environment and wins over this default.");
    }
    Ok(())
}

fn check_theme(path: &Path) -> Result<()> {
    let bytes = fs::read(path).with_context(|| format!("cannot open {}", path.display()))?;
    let package = bundle::read(&bytes).with_context(|| format!("{} is not a usable theme package", path.display()))?;
    let info = &package.info;
    println!("{}: theme '{}' is OK", path.display(), package.name);
    for (label, value) in [
        ("author", &info.author),
        ("version", &info.version),
        ("license", &info.license),
        ("description", &info.description),
    ] {
        if !value.is_empty() {
            println!("  {label}: {value}");
        }
    }
    if let Some(extends) = &info.extends {
        println!("  extends: {extends}");
    }
    println!("  format: {}", info.format);
    println!("  files:");
    for (name, bytes) in &package.files {
        println!("    {name}  ({} bytes)", bytes.len());
    }
    let credits: Vec<_> = info.fonts.iter().chain(&info.frames).collect();
    let unlicensed: Vec<&str> = credits
        .iter()
        .filter(|c| !c.is_licensed())
        .map(|c| c.file.as_str())
        .collect();
    for credit in &credits {
        let by = if credit.author.is_empty() {
            String::new()
        } else {
            format!(" by {}", credit.author)
        };
        let license = if credit.is_licensed() {
            credit.license.as_str()
        } else {
            "no licence recorded"
        };
        println!("  {}{by}: {license}", credit.file);
    }
    if !unlicensed.is_empty() {
        eprintln!("warning: no licence recorded for {}", unlicensed.join(", "));
    }
    Ok(())
}

/// Packs `name` unless it already is a .themd file, checks it, and uploads it.
#[cfg(feature = "publish")]
fn publish(env: &Env, name: &str) -> Result<()> {
    use themd::publish;
    let token = std::env::var("THEMD_TOKEN").unwrap_or_default();
    let token = token.trim();
    if token.is_empty() {
        bail!(
            "set THEMD_TOKEN to an API token. Create one at {}/settings",
            publish::DEFAULT_SERVER
        );
    }
    let server = std::env::var("THEMD_SERVER")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| publish::DEFAULT_SERVER.to_string());

    let path = Path::new(name);
    let is_package = path.extension().is_some_and(|e| e == bundle::EXTENSION) && path.is_file();
    let bytes = if is_package {
        fs::read(path).with_context(|| format!("cannot open {}", path.display()))?
    } else {
        let temp = std::env::temp_dir().join(format!("themd-publish-{}.{}", std::process::id(), bundle::EXTENSION));
        let packed = bundle::export(env, name, Some(&temp), true).and_then(|exported| {
            fs::read(&exported.path).with_context(|| format!("cannot read {}", exported.path.display()))
        });
        let _ = fs::remove_file(&temp);
        packed?
    };
    let package = bundle::read(&bytes).with_context(|| format!("'{name}' is not a usable theme package"))?;
    publish::check(&package).with_context(|| format!("cannot publish '{}'", package.name))?;
    println!(
        "Publishing '{}' version {} to {server} ...",
        package.name,
        package.info.version.trim()
    );
    let published =
        publish::upload(&server, token, &bytes).with_context(|| format!("cannot publish '{}'", package.name))?;
    let what = if published.created {
        "Published new theme"
    } else {
        "Published new version of"
    };
    println!(
        "{what} '{}' {} by {}",
        published.name, published.version, published.owner
    );
    println!("{}", published.url);
    Ok(())
}

fn export_theme(env: &Env, name: &str, output: Option<&Path>, force: bool) -> Result<()> {
    let exported = bundle::export(env, name, output, force)?;
    println!(
        "Packed {} with {} font file(s).",
        exported.path.display(),
        exported.fonts.len()
    );
    if !exported.unlicensed.is_empty() {
        eprintln!();
        eprintln!("No licence is recorded for: {}", exported.unlicensed.join(", "));
        eprintln!("Only share fonts you may pass on. To record author, source and licence, unpack the");
        eprintln!("package, fill in [[fonts]] in theme.toml, and pack the folder again with --export-theme.");
    }
    Ok(())
}

fn print_color(mode: ColorMode, stdout_is_terminal: bool, no_color: bool) -> bool {
    match mode {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => stdout_is_terminal && !no_color,
    }
}

/// `--width`, else the terminal width (capped at the theme's `max_width` if `cap`), else 80.
fn print_width(cli: &Cli, theme: &theme::Theme, stdout_is_terminal: bool, cap: bool) -> usize {
    if let Some(width) = cli.width {
        return usize::from(width).max(1);
    }
    let terminal_width = stdout_is_terminal
        .then(|| ratatui::crossterm::terminal::size().ok().map(|(w, _)| w))
        .flatten();
    let mut width = usize::from(terminal_width.unwrap_or(80));
    if cap && theme.max_width > 0 {
        width = width.min(usize::from(theme.max_width));
    }
    width.max(1)
}

fn write_out(lines: &[ratatui::text::Line], color: bool) -> Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let result = ansi::write_lines(&mut out, lines, color).and_then(|()| out.flush());
    match result {
        // `themd README.md | head` closes the pipe early: that's fine.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => Ok(other?),
    }
}

/// Returns the title for the status bar, the path to reload from, and the Markdown source.
fn read_input(file: Option<&PathBuf>) -> Result<(String, Option<PathBuf>, String)> {
    match file {
        Some(path) if path.as_os_str() != "-" => {
            let src = fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
            Ok((path.display().to_string(), Some(path.clone()), src))
        }
        _ => {
            if io::stdin().is_terminal() {
                bail!("no input. Usage: themd FILE.md  (or pipe Markdown into themd; see themd --help)");
            }
            let mut src = String::new();
            io::stdin().read_to_string(&mut src).context("cannot read stdin")?;
            Ok(("stdin".into(), None, src))
        }
    }
}
