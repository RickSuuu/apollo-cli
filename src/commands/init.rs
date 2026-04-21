use anyhow::Result;
use colored::Colorize;

use crate::config::AplConfig;

pub fn cmd_init(
    portal_url: String,
    token: String,
    env: String,
    app_id: String,
    cluster: String,
    operator: String,
    qps: u32,
) -> Result<()> {
    let cfg = AplConfig {
        portal_url: Some(portal_url),
        token: Some(token),
        default_env: Some(env),
        default_app_id: Some(app_id),
        default_cluster: Some(cluster),
        default_operator: Some(operator),
        rate_limit_qps: Some(qps),
    };
    cfg.save()?;
    let path = AplConfig::path();
    println!("{} {}", "Created".green().bold(), path.display());
    Ok(())
}
