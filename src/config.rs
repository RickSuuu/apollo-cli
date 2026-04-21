use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::constants::{CONFIG_FILE, DEFAULT_CLUSTER, DEFAULT_ENV, DEFAULT_OPERATOR, DEFAULT_RATE_LIMIT_QPS};
use crate::error::AplError;

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct AplConfig {
    pub portal_url: Option<String>,
    pub token: Option<String>,
    pub default_env: Option<String>,
    pub default_app_id: Option<String>,
    pub default_cluster: Option<String>,
    pub default_operator: Option<String>,
    pub rate_limit_qps: Option<u32>,
}

impl AplConfig {
    /// Search for the config file starting from the current directory and
    /// walking up to ancestors (like `.git` discovery). Falls back to
    /// `./CONFIG_FILE` if nothing is found (so `init` creates it in cwd).
    pub fn path() -> PathBuf {
        if let Ok(mut dir) = std::env::current_dir() {
            loop {
                let candidate = dir.join(CONFIG_FILE);
                if candidate.is_file() {
                    return candidate;
                }
                if !dir.pop() {
                    break;
                }
            }
        }
        // Not found anywhere — default to cwd (used by `init`).
        PathBuf::from(CONFIG_FILE)
    }

    pub fn load() -> Result<Self> {
        let path = Self::path();
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(&path)
            .with_context(|| format!("Failed to read {}", path.display()))?;
        toml::from_str(&content).with_context(|| format!("Failed to parse {}", path.display()))
    }

    pub fn save(&self) -> Result<()> {
        let content = toml::to_string_pretty(self)?;
        std::fs::write(Self::path(), content)?;
        Ok(())
    }

    pub fn exists() -> bool {
        Self::path().exists()
    }
}

/// Fully resolved configuration with all required fields populated.
/// Priority: CLI flag > env var (handled by clap) > config file > default.
pub struct Resolved {
    pub portal_url: String,
    pub token: String,
    pub env: String,
    pub app_id: String,
    pub cluster: String,
    pub operator: String,
    pub rate_limit_qps: u32,
}

impl Resolved {
    pub fn from_cli(
        cli_portal_url: Option<&str>,
        cli_token: Option<&str>,
        cli_env: Option<&str>,
        cli_app_id: Option<&str>,
        cli_cluster: Option<&str>,
        cli_operator: Option<&str>,
        cli_qps: Option<u32>,
    ) -> Result<Self> {
        let file = AplConfig::load()?;

        let portal_url = first_of(cli_portal_url, file.portal_url.as_deref())
            .ok_or(AplError::ConfigMissing { field: "portal_url" })?;

        let token = first_of(cli_token, file.token.as_deref())
            .ok_or(AplError::ConfigMissing { field: "token" })?;

        let app_id = first_of(cli_app_id, file.default_app_id.as_deref())
            .ok_or(AplError::ConfigMissing { field: "app_id" })?;

        let env = first_of(cli_env, file.default_env.as_deref()).unwrap_or(DEFAULT_ENV.into());
        let cluster = first_of(cli_cluster, file.default_cluster.as_deref()).unwrap_or(DEFAULT_CLUSTER.into());
        let operator = first_of(cli_operator, file.default_operator.as_deref()).unwrap_or(DEFAULT_OPERATOR.into());
        let rate_limit_qps = cli_qps.or(file.rate_limit_qps).unwrap_or(DEFAULT_RATE_LIMIT_QPS);

        Ok(Self { portal_url, token, env, app_id, cluster, operator, rate_limit_qps })
    }

    pub fn is_pro(&self) -> bool {
        let e = self.env.to_uppercase();
        e == "PRO" || e == "PROD" || e == "PRODUCTION"
    }
}

fn first_of(a: Option<&str>, b: Option<&str>) -> Option<String> {
    a.or(b).map(String::from)
}
