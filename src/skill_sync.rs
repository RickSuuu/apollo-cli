//! Skill synchronization: discover remote skills from GitHub, compare
//! versions, and download updated files to local `.agents/skills/` dirs.
//!
//! Key design: all files for a skill are downloaded to a temp directory
//! first. Only after every file succeeds is the target directory replaced
//! atomically (rename). This prevents half-updated / corrupted states.

use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};
use colored::Colorize;
use reqwest::blocking::Client;
use serde::Deserialize;

use crate::constants::{GITHUB_RAW_BASE, GITHUB_REPO, SKILLS_DIR};
use crate::error::AplError;
use crate::version_check::is_newer;

// ── GitHub Tree API models ─────────────────────────────────────

#[derive(Deserialize)]
struct TreeEntry {
    path: String,
    #[serde(rename = "type")]
    entry_type: String,
}

#[derive(Deserialize)]
struct TreeResponse {
    tree: Vec<TreeEntry>,
}

// ── Public API ─────────────────────────────────────────────────

/// Best-effort skill sync; prints a warning on failure.
pub fn sync_skill(client: &Client) {
    if let Err(e) = sync_skill_inner(client) {
        eprintln!("{} skill sync: {e}", "Warning:".yellow().bold());
    }
}

fn sync_skill_inner(client: &Client) -> Result<()> {
    let tree = fetch_repo_tree(client)?;
    let remote_skills = discover_remote_skills(&tree);

    if remote_skills.is_empty() {
        return Ok(());
    }

    for (skill_name, file_paths) in &remote_skills {
        let remote_skill_md_path = format!("{SKILLS_DIR}/{skill_name}/SKILL.md");
        let remote_content = client
            .get(&format!("{GITHUB_RAW_BASE}/{remote_skill_md_path}"))
            .timeout(Duration::from_secs(10))
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.text());
        let remote_content = match remote_content {
            Ok(c) => c,
            Err(_) => continue,
        };
        let remote_ver = match parse_skill_version(&remote_content) {
            Some(v) => v,
            None => continue,
        };

        let local_dirs = collect_skill_dirs(skill_name);
        for dir in &local_dirs {
            let local_ver = fs::read_to_string(dir.join("SKILL.md"))
                .ok()
                .and_then(|c| parse_skill_version(&c))
                .unwrap_or_else(|| "0.0.0".to_string());

            if !is_newer(&remote_ver, &local_ver) {
                continue;
            }

            // ── Atomic sync: download everything to a temp dir first ──
            let tmp = tempfile::tempdir()
                .context("Failed to create temp dir for skill sync")?;
            let prefix = format!("{SKILLS_DIR}/{skill_name}/");
            let mut all_ok = true;

            for full_path in file_paths {
                let rel = full_path.strip_prefix(&prefix).unwrap_or(full_path);
                let raw_url = format!("{GITHUB_RAW_BASE}/{full_path}");
                let content = client
                    .get(&raw_url)
                    .timeout(Duration::from_secs(10))
                    .send()
                    .and_then(|r| r.error_for_status())
                    .and_then(|r| r.text());
                let content = match content {
                    Ok(c) => c,
                    Err(e) => {
                        eprintln!(
                            "{} failed to download {}: {e}",
                            "Warning:".yellow().bold(),
                            full_path,
                        );
                        all_ok = false;
                        break;
                    }
                };
                let dest = tmp.path().join(rel);
                if let Some(parent) = dest.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                fs::write(&dest, &content)
                    .with_context(|| format!("Failed to write {}", dest.display()))?;
            }

            if !all_ok {
                // Partial download — skip this skill entirely, temp dir
                // is dropped automatically so nothing is left behind.
                eprintln!(
                    "{} skipping {} (incomplete download)",
                    "Warning:".yellow().bold(),
                    skill_name,
                );
                continue;
            }

            // All files downloaded successfully — replace the target dir.
            let backup = dir.with_extension("old");
            if backup.exists() {
                let _ = fs::remove_dir_all(&backup);
            }
            // Move current dir out of the way, then move temp in.
            if dir.exists() {
                fs::rename(dir, &backup)
                    .with_context(|| format!("Failed to back up {}", dir.display()))?;
            }
            if let Err(e) = copy_dir_all(tmp.path(), dir) {
                // Rollback: restore backup.
                if backup.exists() {
                    let _ = fs::remove_dir_all(dir);
                    let _ = fs::rename(&backup, dir);
                }
                eprintln!(
                    "{} failed to install skill {}: {e}",
                    "Warning:".yellow().bold(),
                    skill_name,
                );
                continue;
            }
            let _ = fs::remove_dir_all(&backup);

            println!(
                "{} {} ({} -> {})",
                "Skill updated:".cyan().bold(),
                dir.display(),
                local_ver.dimmed(),
                remote_ver.green(),
            );
        }
    }
    Ok(())
}

// ── Helpers ────────────────────────────────────────────────────

/// Recursively copy a directory tree.
fn copy_dir_all(src: &std::path::Path, dst: &std::path::Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dest = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dest)?;
        } else {
            fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
}

fn fetch_repo_tree(client: &Client) -> Result<TreeResponse> {
    let url = format!(
        "https://api.github.com/repos/{GITHUB_REPO}/git/trees/main?recursive=1"
    );
    let resp = client
        .get(&url)
        .timeout(Duration::from_secs(10))
        .send()?;
    if !resp.status().is_success() {
        let code = resp.status().as_u16();
        let body = resp.text().unwrap_or_default();
        return Err(AplError::HttpStatus { code, body }.into());
    }
    Ok(resp.json()?)
}

/// Discover all skill directories under `skills/` from the repo tree.
fn discover_remote_skills(tree: &TreeResponse) -> HashMap<String, Vec<String>> {
    let mut skills: HashMap<String, Vec<String>> = HashMap::new();
    let prefix = format!("{SKILLS_DIR}/");

    for entry in &tree.tree {
        if entry.entry_type != "blob" || !entry.path.starts_with(&prefix) {
            continue;
        }
        let rest = &entry.path[prefix.len()..];
        if let Some(slash) = rest.find('/') {
            let name = &rest[..slash];
            if rest.ends_with("AGENTS.md") {
                continue;
            }
            skills.entry(name.to_string()).or_default().push(entry.path.clone());
        }
    }

    skills.retain(|_, files| files.iter().any(|f| f.ends_with("/SKILL.md")));
    skills
}

/// Parse the `version:` field from YAML frontmatter.
/// Handles bare values, single-quoted, and double-quoted strings.
fn parse_skill_version(content: &str) -> Option<String> {
    // Strip BOM if present.
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let trimmed = content.trim_start();
    if !trimmed.starts_with("---") {
        return None;
    }
    let after_open = &trimmed[3..];
    let end = after_open.find("---")?;
    let frontmatter = &after_open[..end];
    for line in frontmatter.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("version:") {
            let val = rest.trim().trim_matches('"').trim_matches('\'');
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

/// Find local directories matching a skill name (exact match).
/// Checks `~/.agents/skills/` and `./.agents/skills/`.
fn collect_skill_dirs(skill_name: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let home = env::var("HOME").unwrap_or_default();
    let cwd = env::current_dir().unwrap_or_default();

    let search_roots: Vec<PathBuf> = vec![
        PathBuf::from(&home).join(".agents").join("skills"),
        cwd.join(".agents").join("skills"),
    ];

    for root in &search_roots {
        let entries = match fs::read_dir(root) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let dir_name = entry.file_name();
            if dir_name == skill_name {
                let path = entry.path();
                if path.join("SKILL.md").is_file() {
                    dirs.push(path);
                }
            }
        }
    }

    dirs.sort();
    dirs.dedup();
    dirs
}

// ── Tests ──────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_skill_version() {
        let content = "---\nname: apl-cli\nversion: 0.3.0\ndescription: test\n---\n# Hello";
        assert_eq!(parse_skill_version(content), Some("0.3.0".into()));

        let quoted = "---\nversion: \"1.2.3\"\n---\n";
        assert_eq!(parse_skill_version(quoted), Some("1.2.3".into()));

        assert_eq!(parse_skill_version("no frontmatter"), None);
    }

    #[test]
    fn test_parse_skill_version_with_bom() {
        let content = "\u{feff}---\nversion: 2.0.0\n---\n";
        assert_eq!(parse_skill_version(content), Some("2.0.0".into()));
    }

    #[test]
    fn test_parse_skill_version_single_quoted() {
        let content = "---\nversion: '1.0.0'\n---\n";
        assert_eq!(parse_skill_version(content), Some("1.0.0".into()));
    }

    #[test]
    fn test_parse_skill_version_empty() {
        let content = "---\nversion: \n---\n";
        assert_eq!(parse_skill_version(content), None);
    }
}
