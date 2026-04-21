//! Centralized constants for the entire project.
//!
//! All magic numbers and default strings live here so they stay in sync
//! across `cli.rs`, `config.rs`, `client.rs`, and `upgrade.rs`.

// ── Project / GitHub ───────────────────────────────────────────

/// GitHub owner/repo used for release checks and skill sync.
pub const GITHUB_REPO: &str = "RickSuuu/apl-cli";

/// Base URL for fetching raw files from the default branch.
pub const GITHUB_RAW_BASE: &str =
    "https://raw.githubusercontent.com/RickSuuu/apl-cli/main";

/// Directory name that holds skill definitions inside the repo.
pub const SKILLS_DIR: &str = "skills";

// ── Config file ────────────────────────────────────────────────

/// Name of the per-project configuration file.
pub const CONFIG_FILE: &str = ".apollo-cli.toml";

// ── Apollo defaults ────────────────────────────────────────────

pub const DEFAULT_ENV: &str = "UAT";
pub const DEFAULT_CLUSTER: &str = "default";
pub const DEFAULT_OPERATOR: &str = "apollo";
pub const DEFAULT_RATE_LIMIT_QPS: u32 = 10;

// ── Networking ─────────────────────────────────────────────────

/// Timeout (seconds) for regular Apollo API calls.
pub const HTTP_TIMEOUT_SECS: u64 = 10;

/// Timeout (seconds) for GitHub API version-check calls.
pub const GITHUB_TIMEOUT_SECS: u64 = 3;

/// How often (seconds) to re-check GitHub for a new release (24 h).
pub const VERSION_CHECK_INTERVAL_SECS: u64 = 86400;
