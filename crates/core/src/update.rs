//! In-app update checks against GitHub Releases plus verified asset download.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::time::Duration;

pub const RELEASES_API: &str = "https://api.github.com/repos/mansaj/calibre-lite/releases/latest";
pub const DOWNLOAD_PREFIX: &str = "https://github.com/mansaj/calibre-lite/releases/download/";
pub const RELEASE_PAGE_PREFIX: &str = "https://github.com/mansaj/calibre-lite/releases/";
const MAX_RELEASE_JSON: usize = 2 * 1024 * 1024;
const MAX_UPDATE_BYTES: u64 = 80 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub release_notes: String,
    pub published_at: Option<String>,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_digest: Option<String>,
    pub asset_size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub url: String,
    pub digest: Option<String>,
    pub size: u64,
}

/// Strip a leading `v` and parse numeric major.minor.patch components.
fn version_parts(version: &str) -> (u64, u64, u64) {
    let cleaned = version.trim().trim_start_matches(['v', 'V']);
    let core = cleaned.split(['-', '+']).next().unwrap_or(cleaned);
    let mut parts = core.split('.');
    let parse = |s: Option<&str>| -> u64 {
        s.unwrap_or("0")
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse()
            .unwrap_or(0)
    };
    (
        parse(parts.next()),
        parse(parts.next()),
        parse(parts.next()),
    )
}

/// True when `latest` is a newer dotted version than `current`.
pub fn semver_newer(latest: &str, current: &str) -> bool {
    version_parts(latest) > version_parts(current)
}

/// Pick the artifact matching this OS/arch. Returns None when the release has
/// no usable asset for the platform (UI then falls back to the release page).
pub fn pick_asset(assets: &[ReleaseAsset], os: &str, arch: &str) -> Option<ReleaseAsset> {
    let find = |pred: &dyn Fn(&str) -> bool| assets.iter().find(|a| pred(&a.name)).cloned();
    match os {
        "macos" => {
            if arch == "x86_64" {
                find(&|n| n.to_ascii_lowercase().ends_with(".dmg") && n.contains("x64"))
                    .or_else(|| find(&|n| n.to_ascii_lowercase().ends_with(".dmg")))
            } else {
                find(&|n| n.to_ascii_lowercase().ends_with(".dmg") && n.contains("aarch64"))
                    .or_else(|| find(&|n| n.to_ascii_lowercase().ends_with(".dmg")))
            }
        }
        "windows" => find(&|n| n.to_ascii_lowercase().ends_with("-setup.exe"))
            .or_else(|| find(&|n| n.to_ascii_lowercase().ends_with(".exe")))
            .or_else(|| find(&|n| n.to_ascii_lowercase().ends_with(".msi"))),
        "linux" => find(&|n| n.to_ascii_lowercase().ends_with(".tar.gz"))
            .or_else(|| find(&|n| n.to_ascii_lowercase().ends_with(".deb"))),
        _ => None,
    }
}

/// Parse the GitHub "latest release" JSON payload.
pub fn parse_latest_release(
    body: &str,
    current: &str,
    os: &str,
    arch: &str,
) -> Result<UpdateInfo, String> {
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|e| format!("could not read update information: {e}"))?;
    let tag = value
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "update information did not include a release tag".to_string())?;
    let latest_version = tag.trim().trim_start_matches(['v', 'V']).to_string();
    if latest_version.is_empty() {
        return Err("update information had an empty release tag".to_string());
    }
    let release_url = value
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or(RELEASES_API)
        .to_string();
    let release_notes = value
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let published_at = value
        .get("published_at")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let assets: Vec<ReleaseAsset> = value
        .get("assets")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| {
                    let name = a.get("name")?.as_str()?.to_string();
                    let url = a.get("browser_download_url")?.as_str()?.to_string();
                    let digest = a
                        .get("digest")
                        .and_then(|d| d.as_str())
                        .filter(|d| !d.trim().is_empty())
                        .map(str::to_string);
                    let size = a.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
                    Some(ReleaseAsset {
                        name,
                        url,
                        digest,
                        size,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let asset = pick_asset(&assets, os, arch);
    Ok(UpdateInfo {
        current_version: current.trim().trim_start_matches(['v', 'V']).to_string(),
        update_available: semver_newer(&latest_version, current),
        latest_version,
        release_url,
        release_notes,
        published_at,
        asset_name: asset.as_ref().map(|a| a.name.clone()),
        asset_url: asset.as_ref().map(|a| a.url.clone()),
        asset_digest: asset.as_ref().and_then(|a| a.digest.clone()),
        asset_size: asset.as_ref().map(|a| a.size),
    })
}

/// Fetch and parse the latest GitHub release for the running platform.
pub fn fetch_latest_release(current: &str, os: &str, arch: &str) -> Result<UpdateInfo, String> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .new_agent();
    let mut response = agent
        .get(RELEASES_API)
        .header("User-Agent", "calibre-lite-updater")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("could not check for updates: {e}"))?;
    let status = response.status().as_u16();
    if status == 403 || status == 429 {
        return Err("GitHub is rate limiting update checks; try again later".to_string());
    }
    if !(200..300).contains(&status) {
        return Err(format!(
            "could not check for updates (GitHub returned {status})"
        ));
    }
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_RELEASE_JSON as u64)
        .read_to_string()
        .map_err(|e| format!("could not read update information: {e}"))?;
    parse_latest_release(&body, current, os, arch)
}

/// Download a release asset, enforcing the repo's download URL prefix, an 80 MB
/// cap, and the GitHub-provided SHA-256 digest when present.
pub fn download_asset(url: &str, digest: Option<&str>) -> Result<Vec<u8>, String> {
    if !url.starts_with(DOWNLOAD_PREFIX) {
        return Err("refusing to download an update from an unknown location".to_string());
    }
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(180)))
        .http_status_as_error(false)
        .build()
        .new_agent();
    let mut response = agent
        .get(url)
        .header("User-Agent", "calibre-lite-updater")
        .call()
        .map_err(|e| format!("could not download update: {e}"))?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!(
            "could not download update (GitHub returned {status})"
        ));
    }
    let mut bytes = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(MAX_UPDATE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("could not download update: {e}"))?;
    if bytes.len() as u64 > MAX_UPDATE_BYTES {
        return Err("update download exceeded 80 MB".to_string());
    }
    if bytes.is_empty() {
        return Err("update download was empty".to_string());
    }
    if let Some(expected) = digest {
        if let Some(hex) = expected.strip_prefix("sha256:") {
            let actual = format!("{:x}", Sha256::digest(&bytes));
            if !actual.eq_ignore_ascii_case(hex.trim()) {
                return Err("update download failed its SHA-256 check; try again".to_string());
            }
        }
    }
    Ok(bytes)
}

/// Validate that a release page URL points at this project's GitHub releases.
pub fn is_release_page(url: &str) -> bool {
    url.starts_with(RELEASE_PAGE_PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASE_JSON: &str = r#"{
      "tag_name": "v0.11.0",
      "html_url": "https://github.com/mansaj/calibre-lite/releases/tag/v0.11.0",
      "body": "Release notes",
      "published_at": "2026-12-30T20:00:00Z",
      "assets": [
        {"name":"Calibre.Lite_0.11.0_amd64.deb","browser_download_url":"https://github.com/mansaj/calibre-lite/releases/download/v0.11.0/Calibre.Lite_0.11.0_amd64.deb","size":9000000,"digest":"sha256:aa"},
        {"name":"calibre-lite-0.11.0-x86_64-linux.tar.gz","browser_download_url":"https://github.com/mansaj/calibre-lite/releases/download/v0.11.0/calibre-lite-0.11.0-x86_64-linux.tar.gz","size":8000000,"digest":"sha256:bb"},
        {"name":"Calibre.Lite_0.11.0_aarch64.dmg","browser_download_url":"https://github.com/mansaj/calibre-lite/releases/download/v0.11.0/Calibre.Lite_0.11.0_aarch64.dmg","size":7000000,"digest":"sha256:cc"},
        {"name":"Calibre.Lite_0.11.0_x64-setup.exe","browser_download_url":"https://github.com/mansaj/calibre-lite/releases/download/v0.11.0/Calibre.Lite_0.11.0_x64-setup.exe","size":6000000,"digest":"sha256:dd"},
        {"name":"Calibre.Lite_0.11.0_x64_en-US.msi","browser_download_url":"https://github.com/mansaj/calibre-lite/releases/download/v0.11.0/Calibre.Lite_0.11.0_x64_en-US.msi","size":8400000,"digest":"sha256:ee"}
      ]
    }"#;

    #[test]
    fn semver_comparison() {
        assert!(semver_newer("0.11.0", "0.10.0"));
        assert!(semver_newer("v0.11.0", "0.9.9"));
        assert!(semver_newer("1.0.0", "0.99.99"));
        assert!(!semver_newer("0.10.0", "0.10.0"));
        assert!(!semver_newer("0.9.9", "0.10.0"));
    }

    #[test]
    fn picks_platform_assets() {
        let info = parse_latest_release(RELEASE_JSON, "0.10.0", "macos", "aarch64").unwrap();
        assert!(info.update_available);
        assert_eq!(info.latest_version, "0.11.0");
        assert_eq!(
            info.asset_name.as_deref(),
            Some("Calibre.Lite_0.11.0_aarch64.dmg")
        );

        let win = parse_latest_release(RELEASE_JSON, "0.10.0", "windows", "x86_64").unwrap();
        assert_eq!(
            win.asset_name.as_deref(),
            Some("Calibre.Lite_0.11.0_x64-setup.exe")
        );

        let linux = parse_latest_release(RELEASE_JSON, "0.10.0", "linux", "x86_64").unwrap();
        assert_eq!(
            linux.asset_name.as_deref(),
            Some("calibre-lite-0.11.0-x86_64-linux.tar.gz")
        );
        assert_eq!(linux.asset_digest.as_deref(), Some("sha256:bb"));
    }

    #[test]
    fn current_release_is_not_available() {
        let info = parse_latest_release(RELEASE_JSON, "0.11.0", "macos", "aarch64").unwrap();
        assert!(!info.update_available);
    }

    #[test]
    fn rejects_non_project_downloads() {
        assert!(download_asset("https://evil.example/update.dmg", None).is_err());
        assert!(is_release_page(
            "https://github.com/mansaj/calibre-lite/releases/tag/v0.11.0"
        ));
        assert!(!is_release_page("https://github.com/other/repo/releases"));
    }
}
