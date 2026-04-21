//! Version cache, GitHub release querying, and semver comparison.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use colored::Colorize;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};

use crate::constants::{GITHUB_REPO, GITHUB_TIMEOUT_SECS, VERSION_CHECK_INTERVAL_SECS};
use crate::error::AplError;

// ── GitHub helpers (shared with upgrade + skill_sync) ──────────

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
}

#[derive(Serialize, Deserialize)]
struct VersionCache {
    last_check: u64,
    latest_version: String,
}

fn cache_dir() -> PathBuf {
    let home = env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".apl-cli")
}

fn cache_path() -> PathBuf {
    cache_dir().join("version-cache.json")
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn github_token() -> Option<String> {
    if let Ok(t) = env::var("GITHUB_TOKEN") {
        if !t.is_empty() {
            return Some(t);
        }
    }
    let output = std::process::Command::new("gh")
        .args(["auth", "token"])
        .output()
        .ok()?;
    if output.status.success() {
        let t = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !t.is_empty() {
            return Some(t);
        }
    }
    None
}

pub fn github_client() -> Client {
    let mut headers = reqwest::header::HeaderMap::new();
    if let Some(token) = github_token() {
        if let Ok(val) = reqwest::header::HeaderValue::from_str(&format!("Bearer {token}")) {
            headers.insert(reqwest::header::AUTHORIZATION, val);
        }
    }
    Client::builder()
        .timeout(Duration::from_secs(GITHUB_TIMEOUT_SECS))
        .user_agent(format!("apl-cli/{}", env!("CARGO_PKG_VERSION")))
        .default_headers(headers)
        .build()
        .expect("failed to build HTTP client")
}

// ── Semver utilities ───────────────────────────────────────────

pub fn parse_semver(v: &str) -> Option<(u32, u32, u32)> {
    let parts: Vec<&str> = v.trim_start_matches('v').splitn(3, '.').collect();
    if parts.len() == 3 {
        Some((parts[0].parse().ok()?, parts[1].parse().ok()?, parts[2].parse().ok()?))
    } else {
        None
    }
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(l), Some(c)) => l > c,
        _ => latest != current,
    }
}

// ── GitHub release fetch ───────────────────────────────────────

pub fn fetch_latest_version(client: &Client) -> Result<String> {
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let resp = client.get(&url).send()?;
    if resp.status() == reqwest::StatusCode::FORBIDDEN
        || resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
    {
        return Err(AplError::RateLimited.into());
    }
    let release: GithubRelease = resp.error_for_status()?.json()?;
    Ok(release.tag_name.trim_start_matches('v').to_string())
}

// ── Version cache ──────────────────────────────────────────────

fn read_cache() -> Option<VersionCache> {
    let data = fs::read_to_string(cache_path()).ok()?;
    serde_json::from_str(&data).ok()
}

pub fn write_cache(ver: &str) {
    let cache = VersionCache {
        last_check: now_epoch(),
        latest_version: ver.to_string(),
    };
    if let Ok(json) = serde_json::to_string(&cache) {
        let _ = fs::create_dir_all(cache_dir());
        let _ = fs::write(cache_path(), json);
    }
}

// ── Public API: background version hint ────────────────────────

/// Print a one-line hint to stderr if a newer version is available.
/// Silently does nothing on any error (network, parse, etc.).
pub fn check_version_hint() {
    let _ = check_version_hint_inner();
}

fn check_version_hint_inner() -> Result<()> {
    let current = env!("CARGO_PKG_VERSION");

    let latest = if let Some(cache) = read_cache() {
        if now_epoch() - cache.last_check < VERSION_CHECK_INTERVAL_SECS {
            cache.latest_version
        } else {
            let client = github_client();
            let ver = fetch_latest_version(&client)?;
            write_cache(&ver);
            ver
        }
    } else {
        let client = github_client();
        let ver = fetch_latest_version(&client)?;
        write_cache(&ver);
        ver
    };

    if is_newer(&latest, current) {
        eprintln!(
            "\n{} {} -> {} (run {} to upgrade)",
            "New version available:".yellow(),
            current.dimmed(),
            latest.green().bold(),
            "apl upgrade".cyan().bold(),
        );
    }
    Ok(())
}

// ── Tests ──────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_newer() {
        assert!(is_newer("0.3.0", "0.2.0"));
        assert!(is_newer("0.2.1", "0.2.0"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
    }

    #[test]
    fn test_parse_semver() {
        assert_eq!(parse_semver("0.2.0"), Some((0, 2, 0)));
        assert_eq!(parse_semver("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_semver("bad"), None);
    }
}
