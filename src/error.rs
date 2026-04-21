use std::fmt;

/// Structured error types for the entire project.
///
/// Replaces raw `anyhow::bail!` strings so callers can programmatically
/// match on error variants (e.g. retry on `RateLimited`, skip on `NotFound`).
#[derive(Debug)]
pub enum AplError {
    // ── Config ─────────────────────────────────────────────
    /// A required config field is missing (portal_url / token / app_id).
    ConfigMissing { field: &'static str },

    // ── HTTP / Apollo API ──────────────────────────────────
    /// 401 — token invalid or expired.
    Unauthorized,
    /// 403 — no permission for the requested resource.
    Forbidden { detail: String },
    /// 404 — resource not found (appId / env / namespace / key).
    NotFound { detail: String },
    /// Any other non-2xx HTTP status.
    HttpStatus { code: u16, body: String },
    /// Network-level failure (timeout, DNS, connection refused …).
    Network { source: reqwest::Error },

    // ── Business rules ─────────────────────────────────────
    /// Write operation attempted against a PRO environment.
    ProWriteBlocked,
    /// Interactive confirmation needed but stdin is not a terminal.
    ConfirmationRequired,

    // ── Upgrade ────────────────────────────────────────────
    /// GitHub API rate limit hit (403 / 429).
    RateLimited,
    /// Current platform is not supported for auto-upgrade.
    UnsupportedPlatform,
    /// Binary upgrade failed (download, extraction, replacement …).
    UpgradeFailed { detail: String },
}

impl fmt::Display for AplError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConfigMissing { field } => write!(
                f,
                "{field} not set. Run: apl init --portal-url <url> --token <token> --app-id <id>"
            ),
            Self::Unauthorized => write!(f, "401 Unauthorized: token invalid or expired"),
            Self::Forbidden { detail } => write!(f, "403 Forbidden: no permission for this namespace. {detail}"),
            Self::NotFound { detail } => write!(f, "404 Not Found: check appId / env / namespace / key. {detail}"),
            Self::HttpStatus { code, body } => write!(f, "HTTP {code}: {body}"),
            Self::Network { source } => write!(f, "Network error: {source}"),

            Self::ProWriteBlocked => write!(
                f,
                "Write operations are blocked for PRO environment. \
                 Use Apollo Portal directly for production changes."
            ),
            Self::ConfirmationRequired => write!(
                f,
                "Confirmation required but stdin is not a terminal. \
                 Pass --yes to skip, or run in an interactive terminal."
            ),

            Self::RateLimited => write!(
                f,
                "GitHub API rate limit exceeded. Try again later or set GITHUB_TOKEN."
            ),
            Self::UnsupportedPlatform => write!(
                f,
                "Unsupported platform. Please install manually from https://github.com/RickSuuu/apl-cli"
            ),
            Self::UpgradeFailed { detail } => write!(f, "Upgrade failed: {detail}"),
        }
    }
}

impl std::error::Error for AplError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Network { source } => Some(source),
            _ => None,
        }
    }
}

/// Convenience: allow `?` on `reqwest::Error` to produce `AplError::Network`.
impl From<reqwest::Error> for AplError {
    fn from(e: reqwest::Error) -> Self {
        Self::Network { source: e }
    }
}
