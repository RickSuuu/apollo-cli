use anyhow::{bail, Result};
use colored::Colorize;

use crate::config::AplConfig;

pub fn cmd_show(field: Option<&str>) -> Result<()> {
    if !AplConfig::exists() {
        println!(
            "{} .apollo-cli.toml not found in current or parent directories.",
            "Warning:".yellow().bold()
        );
        println!("Run `apl init` to create one.");
        return Ok(());
    }
    let cfg = AplConfig::load()?;

    let fields: &[(&str, String)] = &[
        ("portal_url", cfg.portal_url.as_deref().unwrap_or("(not set)").into()),
        ("token",      mask_token(cfg.token.as_deref())),
        ("env",        cfg.default_env.as_deref().unwrap_or("UAT").into()),
        ("app_id",     cfg.default_app_id.as_deref().unwrap_or("(not set)").into()),
        ("cluster",    cfg.default_cluster.as_deref().unwrap_or("default").into()),
        ("operator",   cfg.default_operator.as_deref().unwrap_or("apollo").into()),
        ("qps",        cfg.rate_limit_qps.unwrap_or(10).to_string()),
    ];

    if let Some(name) = field {
        match fields.iter().find(|(k, _)| *k == name) {
            Some((_, v)) => println!("{v}"),
            None => bail!(
                "Unknown field: \"{name}\". Available: {}",
                fields.iter().map(|(k, _)| *k).collect::<Vec<_>>().join(", ")
            ),
        }
    } else {
        println!("{}", "Current configuration:".bold());
        for (k, v) in fields {
            println!("  {:<10} : {v}", k);
        }
    }
    Ok(())
}

fn mask_token(t: Option<&str>) -> String {
    match t {
        None => "(not set)".into(),
        Some(s) if s.len() <= 8 => "****".into(),
        Some(s) => format!("{}****{}", &s[..4], &s[s.len() - 4..]),
    }
}
