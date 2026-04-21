use anyhow::Result;
use colored::Colorize;

use crate::cli::Cli;
use crate::client::ApolloClient;
use crate::models::PublishRequest;

use super::{confirm, guard_pro_write, resolve};

pub fn cmd_publish(
    cli: &Cli,
    ns: &str,
    title: Option<String>,
    comment: Option<String>,
    operator: Option<&str>,
    yes: bool,
) -> Result<()> {
    let r = resolve(cli, operator)?;
    guard_pro_write(&r)?;
    let c = ApolloClient::new(&r);

    let release_title = title.unwrap_or_else(default_release_title);

    println!();
    println!("  {} namespace", "PUBLISH".cyan().bold());
    println!("  Env       : {}", r.env);
    println!("  App       : {}", r.app_id);
    println!("  Namespace : {}", ns);
    println!("  Title     : {}", release_title);
    if let Some(ref c) = comment {
        println!("  Comment   : {}", c);
    }
    println!("  Operator  : {}", r.operator);
    println!();

    if !confirm("Proceed?", yes)? {
        println!("Cancelled.");
        return Ok(());
    }

    let req = PublishRequest {
        release_title,
        release_comment: comment,
        released_by: r.operator.clone(),
    };
    let info = c.publish(ns, &req)?;
    println!("{} Release: {}", "Published.".green().bold(), info.name);
    Ok(())
}

fn default_release_title() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("apl-cli-release-{ts}")
}
