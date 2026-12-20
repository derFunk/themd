//! Uploads a theme package to the gallery on themd.sh (`themd --publish`).
//!
//! The server keeps one theme per owner and package name: uploading a package with a name
//! you already published adds a new version. It needs an API token (created on
//! <https://themd.sh/settings>), a semantic `version` higher than the last one, and a licence
//! for every bundled font and frame.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use crate::bundle::Package;

/// Where themes are published unless `THEMD_SERVER` says otherwise.
pub const DEFAULT_SERVER: &str = "https://themd.sh";

/// What the server says about a published theme.
#[derive(Debug, Deserialize)]
pub struct Published {
    pub name: String,
    pub owner: String,
    pub version: String,
    /// True for the first upload of this theme, false for a new version.
    pub created: bool,
    pub url: String,
}

#[derive(Debug, Deserialize)]
struct ApiError {
    error: String,
    current_version: Option<String>,
}

/// Problems the server would refuse, found before uploading.
pub fn check(package: &Package) -> Result<()> {
    if package.info.version.trim().is_empty() {
        bail!("theme.toml needs a version to publish, such as version = \"1.0.0\"");
    }
    let unlicensed: Vec<&str> = package
        .info
        .fonts
        .iter()
        .chain(&package.info.frames)
        .filter(|credit| !credit.is_licensed())
        .map(|credit| credit.file.as_str())
        .collect();
    if !unlicensed.is_empty() {
        bail!(
            "no licence is recorded for {}. Record author, source and license in [[fonts]] in \
             theme.toml (and license in each frame file), or leave the file out",
            unlicensed.join(", ")
        );
    }
    Ok(())
}

/// Sends a `.themd` package to `server` as the owner of `token`.
pub fn upload(server: &str, token: &str, package: &[u8]) -> Result<Published> {
    let url = format!("{}/api/themes", server.trim_end_matches('/'));
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(120)))
        .user_agent(concat!("themd/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let mut response = agent
        .post(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/octet-stream")
        .send(package)
        .with_context(|| format!("cannot reach {url}"))?;
    let status = response.status().as_u16();
    let body = response
        .body_mut()
        .read_to_string()
        .with_context(|| format!("cannot read the answer from {url}"))?;
    if (200..300).contains(&status) {
        return serde_json::from_str(&body).with_context(|| format!("unexpected answer from {url}: {body}"));
    }
    match serde_json::from_str::<ApiError>(&body) {
        Ok(err) => match err.current_version {
            Some(current) if status == 409 => bail!("{} (published version: {current})", err.error),
            _ => bail!("{} (HTTP {status})", err.error),
        },
        Err(_) => bail!(
            "{url} answered HTTP {status}: {}",
            body.chars().take(300).collect::<String>()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle::{Credit, Info};
    use std::collections::BTreeMap;

    fn package(version: &str, fonts: Vec<Credit>) -> Package {
        Package {
            name: "demo".into(),
            files: BTreeMap::new(),
            info: Info {
                version: version.into(),
                fonts,
                ..Info::default()
            },
        }
    }

    #[test]
    fn needs_a_version() {
        let err = check(&package(" ", vec![])).unwrap_err().to_string();
        assert!(err.contains("needs a version"), "{err}");
        check(&package("1.0.0", vec![])).unwrap();
    }

    #[test]
    fn needs_a_licence_for_every_font() {
        let font = |license: &str| Credit {
            file: "fonts/a.tdf".into(),
            license: license.into(),
            ..Credit::default()
        };
        let err = check(&package("1.0.0", vec![font("")])).unwrap_err().to_string();
        assert!(err.contains("fonts/a.tdf"), "{err}");
        check(&package("1.0.0", vec![font("CC-BY-4.0")])).unwrap();
    }
}
