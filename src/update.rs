// Zanbaq
// Copyright (C) 2026 Khalid Alkhaldi
// Email: k.t.alkhaldi@gmail.com
// Source: https://github.com/khalidt/Zanbaq
//
// This file is part of Zanbaq.
//
// Licensed under the PolyForm Noncommercial License 1.0.0.
// See the LICENSE file in the project root for full license terms.
//
// Commercial use is prohibited.

//! Updates: check GitHub for a newer release of Zanbaq and install it.
//!
//! Releases are published at https://github.com/khalidt/Zanbaq/releases.
//! Each release carries one ready-to-run program per platform (see
//! `asset_name`) and a `SHA256SUMS.txt` file. Installing downloads the
//! program for this computer, checks its SHA-256 against that file, and puts
//! it in place of the running program; the new version starts after a
//! restart.

use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::Duration;

pub const REPO: &str = "khalidt/Zanbaq";
pub const RELEASES_PAGE: &str = "https://github.com/khalidt/Zanbaq/releases";
const SUMS: &str = "SHA256SUMS.txt";
/// The largest download accepted (the program is far smaller).
const MAX_DOWNLOAD: u64 = 400 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    /// Version number without the leading "v", e.g. "1.29.0".
    pub version: String,
    pub notes: String,
    pub page: String,
    /// Download address of the program for this computer, if the release has one.
    pub program: Option<String>,
    /// Download address of the release's checksum list.
    pub sums: Option<String>,
}

/// The name of the release file holding the program for this computer.
pub fn asset_name() -> Option<&'static str> {
    if cfg!(target_os = "macos") {
        Some("zanbaq-macos-universal")
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("zanbaq-windows-x86_64.exe")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("zanbaq-linux-x86_64")
    } else {
        None
    }
}

/// "v1.2.3" or "1.2.3-beta" as numbers [1, 2, 3].
fn numbers(v: &str) -> Vec<u64> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let core = v.split(['-', '+']).next().unwrap_or("");
    core.split('.').map(|p| p.trim().parse::<u64>().unwrap_or(0)).collect()
}

/// Is version `a` newer than version `b`?
pub fn is_newer(a: &str, b: &str) -> bool {
    let (x, y) = (numbers(a), numbers(b));
    let n = x.len().max(y.len());
    for i in 0..n {
        let (p, q) = (x.get(i).copied().unwrap_or(0), y.get(i).copied().unwrap_or(0));
        if p != q {
            return p > q;
        }
    }
    false
}

fn agent() -> ureq::Agent {
    // Secure connections use rustls with the ring provider. (It is marked
    // deprecated only because it lacks post-quantum key exchange; the
    // alternative needs extra build tools on Windows.)
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .user_agent(format!("Zanbaq/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// Read a release from GitHub's description of it.
pub fn parse_release(v: &serde_json::Value) -> Option<Release> {
    let tag = v.get("tag_name")?.as_str()?;
    if v.get("draft").and_then(|d| d.as_bool()).unwrap_or(false) {
        return None;
    }
    let mut program = None;
    let mut sums = None;
    for a in v.get("assets").and_then(|a| a.as_array()).map(|a| a.as_slice()).unwrap_or(&[]) {
        let (Some(name), Some(url)) = (a.get("name").and_then(|n| n.as_str()), a.get("browser_download_url").and_then(|u| u.as_str())) else {
            continue;
        };
        if Some(name) == asset_name() {
            program = Some(url.to_string());
        } else if name == SUMS {
            sums = Some(url.to_string());
        }
    }
    Some(Release {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        notes: v.get("body").and_then(|b| b.as_str()).unwrap_or("").replace("\r\n", "\n"),
        page: v.get("html_url").and_then(|u| u.as_str()).unwrap_or(RELEASES_PAGE).to_string(),
        program,
        sums,
    })
}

/// The latest published release (None if nothing is published yet).
pub fn latest() -> Result<Option<Release>, String> {
    // ZANBAQ_UPDATE_URL points somewhere else (used for testing).
    let url = std::env::var("ZANBAQ_UPDATE_URL").unwrap_or_else(|_| format!("https://api.github.com/repos/{REPO}/releases/latest"));
    match agent().get(&url).header("Accept", "application/vnd.github+json").call() {
        Ok(mut r) => {
            let v: serde_json::Value = r.body_mut().read_json().map_err(|e| format!("Couldn't read the release information: {e}"))?;
            Ok(parse_release(&v))
        }
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        Err(e) => Err(format!("Couldn't reach GitHub ({e}).")),
    }
}

/// A release newer than this program, if there is one.
pub fn check() -> Result<Option<Release>, String> {
    Ok(latest()?.filter(|r| is_newer(&r.version, env!("CARGO_PKG_VERSION"))))
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let mut r = agent().get(url).call().map_err(|e| format!("Download failed ({e})."))?;
    r.body_mut().with_config().limit(MAX_DOWNLOAD).read_to_vec().map_err(|e| format!("Download failed ({e})."))
}

/// The program the running app was started from (inside the .app on macOS).
fn program_path() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Can't find the running program ({e})."))?;
    Ok(std::fs::canonicalize(&exe).unwrap_or(exe))
}

/// Download the release's program, check it, and put it in place of the
/// running one. Returns where it was installed.
pub fn install(rel: &Release) -> Result<PathBuf, String> {
    let url = rel.program.as_deref().ok_or("This release has no ready-made download for this computer. Get it from the release page.")?;
    let name = asset_name().unwrap_or("");
    let sums_url = rel.sums.as_deref().ok_or("This release has no checksum list, so the download can't be verified. Get it from the release page.")?;
    let sums = String::from_utf8_lossy(&download(sums_url)?).into_owned();
    let expected = sums
        .lines()
        .filter_map(|l| {
            let mut p = l.split_whitespace();
            let (h, f) = (p.next()?, p.next()?);
            (f.trim_start_matches('*') == name).then(|| h.to_ascii_lowercase())
        })
        .next()
        .ok_or("The checksum list doesn't cover this computer's download.")?;
    let bytes = download(url)?;
    let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if got != expected {
        return Err("The download doesn't match its checksum, so it was not installed.".into());
    }
    replace_program(&bytes)
}

fn replace_program(bytes: &[u8]) -> Result<PathBuf, String> {
    let exe = program_path()?;
    let file = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "zanbaq".into());
    let fresh = exe.with_file_name(format!("{file}.new"));
    let denied = |e: std::io::Error| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            "Zanbaq isn't allowed to replace itself in this folder. Download the new version from the release page.".to_string()
        } else {
            format!("Couldn't install the update ({e}).")
        }
    };
    std::fs::write(&fresh, bytes).map_err(denied)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fresh, std::fs::Permissions::from_mode(0o755)).map_err(denied)?;
    }
    #[cfg(windows)]
    {
        // A running program can't be overwritten on Windows, but it can be renamed.
        let old = exe.with_file_name(format!("{file}.old"));
        let _ = std::fs::remove_file(&old);
        std::fs::rename(&exe, &old).map_err(denied)?;
        if let Err(e) = std::fs::rename(&fresh, &exe) {
            let _ = std::fs::rename(&old, &exe);
            return Err(denied(e));
        }
    }
    #[cfg(not(windows))]
    std::fs::rename(&fresh, &exe).map_err(denied)?;
    #[cfg(target_os = "macos")]
    {
        // Inside an app bundle, seal the bundle again with a local signature.
        if let Some(bundle) = exe.ancestors().find(|p| p.extension().map(|e| e == "app").unwrap_or(false)) {
            let _ = std::process::Command::new("/usr/bin/codesign").args(["--force", "--deep", "--sign", "-"]).arg(bundle).output();
        }
    }
    Ok(exe)
}

/// Remove what an earlier update left behind (Windows keeps the old program
/// next to the new one until the next start).
pub fn tidy() {
    if let Ok(exe) = program_path() {
        if let Some(file) = exe.file_name().map(|n| n.to_string_lossy().into_owned()) {
            let _ = std::fs::remove_file(exe.with_file_name(format!("{file}.old")));
            let _ = std::fs::remove_file(exe.with_file_name(format!("{file}.new")));
        }
    }
}

/// Start the newly installed program.
pub fn relaunch(exe: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if let Some(bundle) = exe.ancestors().find(|p| p.extension().map(|e| e == "app").unwrap_or(false)) {
        return std::process::Command::new("/usr/bin/open").arg("-n").arg(bundle).spawn().map(|_| ()).map_err(|e| e.to_string());
    }
    std::process::Command::new(exe).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare() {
        assert!(is_newer("1.29.0", "1.28.0"));
        assert!(is_newer("v2.0.0", "1.99.9"));
        assert!(is_newer("1.28.1", "1.28"));
        assert!(!is_newer("1.28.0", "1.28.0"));
        assert!(!is_newer("1.27.9", "1.28.0"));
        assert!(!is_newer("1.28.0-beta", "1.28.0"));
    }

    #[test]
    fn release_is_read() {
        let name = asset_name().unwrap_or("none");
        let v = serde_json::json!({
            "tag_name": "v9.1.0",
            "html_url": "https://github.com/khalidt/Zanbaq/releases/tag/v9.1.0",
            "body": "Notes\r\nmore",
            "draft": false,
            "assets": [
                {"name": name, "browser_download_url": "https://example.com/prog"},
                {"name": "SHA256SUMS.txt", "browser_download_url": "https://example.com/sums"},
                {"name": "other.zip", "browser_download_url": "https://example.com/other"}
            ]
        });
        let r = parse_release(&v).expect("release");
        assert_eq!(r.version, "9.1.0");
        assert_eq!(r.notes, "Notes\nmore");
        assert_eq!(r.sums.as_deref(), Some("https://example.com/sums"));
        if asset_name().is_some() {
            assert_eq!(r.program.as_deref(), Some("https://example.com/prog"));
        }
    }
}
