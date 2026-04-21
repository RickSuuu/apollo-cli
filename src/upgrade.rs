//! Binary self-upgrade: download the latest release from GitHub and
//! replace the current executable, then trigger skill sync.

use std::env;
use std::fs;
use std::io::Write;
use std::time::Duration;

use anyhow::{Context, Result};
use colored::Colorize;

use crate::error::AplError;
use crate::skill_sync;
use crate::version_check::{
    fetch_latest_version, github_client, is_newer, write_cache,
};

pub use crate::version_check::check_version_hint;

pub fn cmd_upgrade() -> Result<()> {
    let current = env!("CARGO_PKG_VERSION");
    let client = github_client();

    println!("{}", "Checking for updates...".dimmed());
    let latest = fetch_latest_version(&client)
        .context("Failed to check latest version from GitHub")?;

    write_cache(&latest);

    if !is_newer(&latest, current) {
        println!(
            "{} You are already on the latest version ({}).",
            "Up to date.".green().bold(),
            current,
        );
        return Ok(());
    }

    println!(
        "  Current : {}\n  Latest  : {}",
        current.dimmed(),
        latest.green().bold(),
    );

    let target = detect_target()?;
    let url = format!(
        "https://github.com/{}/releases/download/v{latest}/apl-{target}.tar.gz",
        crate::constants::GITHUB_REPO,
    );
    println!("  Target  : {target}");
    println!("{}", "Downloading...".dimmed());

    let bytes = client
        .get(&url)
        .timeout(Duration::from_secs(60))
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.bytes())
        .context("Failed to download release binary")?;

    let tmp = tempfile::tempdir().context("Failed to create temp dir")?;
    let tarball = tmp.path().join("apl.tar.gz");
    let mut f = fs::File::create(&tarball)?;
    f.write_all(&bytes)?;
    drop(f);

    let status = std::process::Command::new("tar")
        .args(["xzf", &tarball.to_string_lossy(), "-C", &tmp.path().to_string_lossy()])
        .status()
        .context("Failed to run tar")?;
    if !status.success() {
        return Err(AplError::UpgradeFailed { detail: "tar extraction failed".into() }.into());
    }

    let new_bin = tmp.path().join("apl");
    if !new_bin.exists() {
        return Err(AplError::UpgradeFailed {
            detail: "Extracted archive does not contain 'apl' binary".into(),
        }.into());
    }

    let current_exe = env::current_exe().context("Cannot determine current executable path")?;
    let dest = fs::canonicalize(&current_exe).unwrap_or(current_exe);

    let backup = dest.with_extension("old");
    if backup.exists() {
        let _ = fs::remove_file(&backup);
    }
    fs::rename(&dest, &backup)
        .with_context(|| format!("Failed to back up current binary ({}). Try with sudo?", dest.display()))?;

    if let Err(e) = fs::copy(&new_bin, &dest) {
        let _ = fs::rename(&backup, &dest);
        return Err(AplError::UpgradeFailed {
            detail: format!("Failed to install new binary: {e}. Rolled back to previous version."),
        }.into());
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dest, fs::Permissions::from_mode(0o755));
    }

    let _ = fs::remove_file(&backup);

    println!(
        "\n{} apl {} -> {}",
        "Upgraded!".green().bold(),
        current,
        latest.green().bold(),
    );

    skill_sync::sync_skill(&client);
    Ok(())
}

fn detect_target() -> Result<&'static str> {
    #[cfg(all(target_arch = "x86_64", target_os = "linux"))]
    { Ok("x86_64-unknown-linux-gnu") }
    #[cfg(all(target_arch = "aarch64", target_os = "linux"))]
    { Ok("aarch64-unknown-linux-gnu") }
    #[cfg(all(target_arch = "x86_64", target_os = "macos"))]
    { Ok("x86_64-apple-darwin") }
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    { Ok("aarch64-apple-darwin") }
    #[cfg(not(any(
        all(target_arch = "x86_64", target_os = "linux"),
        all(target_arch = "aarch64", target_os = "linux"),
        all(target_arch = "x86_64", target_os = "macos"),
        all(target_arch = "aarch64", target_os = "macos"),
    )))]
    { Err(AplError::UnsupportedPlatform.into()) }
}
