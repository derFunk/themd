//! Runs the themd binary the way people do, with a clean environment for each run.

use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

const SAMPLE: &str = "tests/fixtures/sample.md";

/// A themd command with its own config folder and none of the caller's themd settings.
fn themd(config: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_themd"));
    cmd.env_clear()
        .env("HOME", config)
        .env("XDG_CONFIG_HOME", config)
        .env("LANG", "en_US.UTF-8")
        .env("PATH", std::env::var_os("PATH").unwrap_or_default());
    // Keep coverage measurement (cargo llvm-cov) working for the binary.
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        cmd.env("LLVM_PROFILE_FILE", profile);
    }
    cmd
}

fn run(cmd: &mut Command) -> Output {
    cmd.stdin(Stdio::null()).output().expect("themd runs")
}

fn stdout(output: &Output) -> String {
    assert!(
        output.status.success(),
        "themd failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).expect("UTF-8 output")
}

fn stderr(output: &Output) -> String {
    assert!(!output.status.success(), "themd should have failed");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn prints_without_markup() {
    let dir = tempfile::tempdir().unwrap();
    let out = stdout(&run(themd(dir.path()).args(["-w", "80", SAMPLE])));
    assert!(
        !out.contains("**") && !out.contains("```") && !out.contains("## "),
        "{out}"
    );
    assert!(out.contains("Opens the viewer"));
    assert!(!out.contains('\x1b'), "no colours when the output is not a terminal");
}

#[test]
fn reads_stdin() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = themd(dir.path())
        .args(["-w", "60", "--color", "never"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"Hello *world*\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(stdout(&output).trim(), "Hello world");
}

#[test]
fn colour_options() {
    let dir = tempfile::tempdir().unwrap();
    let always = stdout(&run(themd(dir.path()).args(["-w", "60", "--color", "always", SAMPLE])));
    assert!(always.contains("\x1b["));
    let never = stdout(&run(themd(dir.path()).args(["-w", "60", "--color", "never", SAMPLE])));
    assert!(!never.contains('\x1b'));
}

#[test]
fn plain_locale_means_ascii() {
    let dir = tempfile::tempdir().unwrap();
    let out = stdout(&run(themd(dir.path())
        .env("LANG", "C")
        .args(["-w", "80", "-t", "bbs", SAMPLE])));
    assert!(out.is_ascii(), "{out}");
}

#[test]
fn frame_switches() {
    let dir = tempfile::tempdir().unwrap();
    let skull = "▄█████▄";
    let framed = stdout(&run(themd(dir.path()).args(["-w", "100", "-t", "bbs", SAMPLE])));
    assert!(framed.contains(skull));
    let off = stdout(&run(themd(dir.path()).args([
        "-w",
        "100",
        "-t",
        "bbs",
        "--no-frame",
        SAMPLE,
    ])));
    assert!(!off.contains(skull));
    let env_off = stdout(&run(themd(dir.path())
        .env("THEMD_NO_FRAME", "1")
        .args(["-w", "100", "-t", "bbs", SAMPLE])));
    assert!(!env_off.contains(skull));
    let narrow = stdout(&run(themd(dir.path()).args(["-w", "45", "-t", "bbs", SAMPLE])));
    assert!(!narrow.contains(skull), "too narrow for the skulls");
}

#[test]
fn helpful_errors() {
    let dir = tempfile::tempdir().unwrap();
    let missing_theme = stderr(&run(themd(dir.path()).args(["-t", "nope", SAMPLE])));
    assert!(missing_theme.contains("theme 'nope' not found"), "{missing_theme}");
    let missing_file = stderr(&run(themd(dir.path()).arg("no-such-file.md")));
    assert!(missing_file.contains("cannot read no-such-file.md"), "{missing_file}");
}

#[test]
fn own_themes_export_and_install() {
    let dir = tempfile::tempdir().unwrap();
    let themes = dir.path().join("themd/themes");
    std::fs::create_dir_all(&themes).unwrap();
    std::fs::write(themes.join("mine.toml"), "extends = \"bbs\"\nmax_width = 90\n").unwrap();

    let list = stdout(&run(themd(dir.path()).arg("--list-themes")));
    assert!(list.contains("bbs  (built-in)") && list.contains("mine  ("), "{list}");

    let package = dir.path().join("mine.themd");
    let packed = stdout(&run(themd(dir.path())
        .args(["--export-theme", "mine", "-o"])
        .arg(&package)));
    assert!(packed.contains("Packed"), "{packed}");

    let other = tempfile::tempdir().unwrap();
    let installed = stdout(&run(themd(other.path()).arg("--install-theme").arg(&package)));
    assert!(installed.contains("Installed theme 'mine'"), "{installed}");
    stdout(&run(themd(other.path()).args(["-t", "mine", "-w", "80", SAMPLE])));
    let again = stderr(&run(themd(other.path()).arg("--install-theme").arg(&package)));
    assert!(again.contains("force"), "{again}");

    let checked = stdout(&run(themd(other.path()).arg("--check-theme").arg(&package)));
    assert!(checked.contains("theme 'mine' is OK"), "{checked}");
    assert!(
        checked.contains("extends: bbs") && checked.contains("format: 1"),
        "{checked}"
    );
    let not_package = stderr(&run(themd(other.path()).args(["--check-theme", SAMPLE])));
    assert!(not_package.contains("not a usable theme package"), "{not_package}");
}

#[test]
fn demo_as_html_and_svg() {
    let dir = tempfile::tempdir().unwrap();
    let html = stdout(&run(
        themd(dir.path()).args(["--demo", "-t", "bbs", "-w", "90", "--format", "html"])
    ));
    assert!(
        html.starts_with("<pre class=\"themd\"") && html.trim_end().ends_with("</pre>"),
        "{html}"
    );
    assert!(html.contains("Big headings in TheDraw"), "the demo document");
    let svg = stdout(&run(themd(dir.path()).args(["--demo", "-w", "90", "--format", "svg"])));
    assert!(
        svg.starts_with("<svg ") && svg.contains("width=\"720\""),
        "90 columns of 8 pixels"
    );
    assert!(!svg.contains('\u{1b}'), "no escape codes in SVG");
}

#[test]
fn font_samples() {
    let dir = tempfile::tempdir().unwrap();
    let gallery = stdout(&run(themd(dir.path()).args([
        "--fonts",
        "fonts/themd.tdf",
        "--sample",
        "Hi",
        "-w",
        "60",
    ])));
    assert!(gallery.contains("tdf:fonts/themd.tdf#0"), "{gallery}");
    let one = stdout(&run(themd(dir.path()).args([
        "--fonts",
        "bitmap:half",
        "--sample",
        "Hi",
        "-w",
        "60",
    ])));
    assert!(one.starts_with("bitmap:half"), "{one}");
    let missing = stderr(&run(themd(dir.path()).args(["--fonts", "fonts/themd.tdf#9"])));
    assert!(missing.contains("no font '9'"), "{missing}");
}

#[test]
fn default_theme_from_set_default() {
    let dir = tempfile::tempdir().unwrap();
    let page = |cmd: &mut Command| stdout(&run(cmd.args(["-w", "80", "--color", "always", SAMPLE])));
    let plain = page(&mut themd(dir.path()));
    let bbs = page(themd(dir.path()).args(["-t", "bbs"]));
    assert_ne!(plain, bbs);

    let said = stdout(&run(themd(dir.path()).args(["--set-default", "bbs"])));
    assert!(said.contains("Default theme is now 'bbs'"), "{said}");
    let config = std::fs::read_to_string(dir.path().join("themd/config.toml")).unwrap();
    assert!(config.contains("theme = \"bbs\""), "{config}");
    assert_eq!(page(&mut themd(dir.path())), bbs, "the saved default is used");

    // -t and THEMD_THEME still win over the saved default.
    let space = page(themd(dir.path()).args(["-t", "space"]));
    assert_ne!(space, bbs);
    assert_eq!(page(themd(dir.path()).env("THEMD_THEME", "space")), space);
    assert_eq!(
        page(themd(dir.path()).env("THEMD_THEME", "")),
        bbs,
        "an empty THEMD_THEME is not set"
    );

    // A theme that does not load is refused and the old default stays.
    let err = stderr(&run(themd(dir.path()).args(["--set-default", "nope"])));
    assert!(err.contains("'nope' cannot be the default theme"), "{err}");
    assert_eq!(page(&mut themd(dir.path())), bbs);

    // Back to the standard look.
    stdout(&run(themd(dir.path()).args(["--set-default", "default"])));
    assert_eq!(page(&mut themd(dir.path())), plain);
}

#[test]
fn default_theme_errors_name_the_config_file() {
    let dir = tempfile::tempdir().unwrap();
    let theme = dir.path().join("mine.toml");
    std::fs::write(&theme, "name = \"mine\"\n").unwrap();
    stdout(&run(themd(dir.path()).args(["--set-default", theme.to_str().unwrap()])));
    std::fs::remove_file(&theme).unwrap();
    let err = stderr(&run(themd(dir.path()).args(["-w", "80", SAMPLE])));
    assert!(
        err.contains("cannot load the default theme") && err.contains("config.toml"),
        "{err}"
    );
    // -t still works.
    stdout(&run(themd(dir.path()).args(["-t", "classic", "-w", "80", SAMPLE])));

    std::fs::write(dir.path().join("themd/config.toml"), "theme = [").unwrap();
    let err = stderr(&run(themd(dir.path()).args(["-w", "80", SAMPLE])));
    assert!(err.contains("not valid TOML"), "{err}");
}
