use anyhow::Result;
use colored::Colorize;

use crate::cli::Cli;
use crate::client::ApolloClient;
use crate::models::UpdateItemRequest;

use super::{confirm, guard_pro_write, resolve};

pub fn cmd_set(
    cli: &Cli,
    ns: &str,
    key: &str,
    value: &str,
    comment: Option<String>,
    operator: Option<&str>,
    yes: bool,
) -> Result<()> {
    let r = resolve(cli, operator)?;
    guard_pro_write(&r)?;
    let c = ApolloClient::new(&r);

    let existing = c.try_get_item(ns, key)?;
    let is_new = existing.is_none();
    let old_value = existing.as_ref().map(|e| e.value.as_str());

    if !is_new && old_value == Some(value) {
        println!("Value is already \"{}\". Nothing to do.", value);
        return Ok(());
    }

    println!();
    if is_new {
        println!("  {} new configuration", "CREATE".green().bold());
    } else {
        println!("  {} configuration", "UPDATE".yellow().bold());
    }
    println!("  Env       : {}", r.env);
    println!("  App       : {}", r.app_id);
    println!("  Namespace : {}", ns);
    println!("  Key       : {}", key);
    if let Some(old) = old_value {
        println!("  Old Value : {}", old.dimmed());
    }
    println!("  New Value : {}", value.green());
    if is_new {
        if let Some(ref c) = comment {
            println!("  Comment   : {}", c);
        }
    } else {
        if comment.is_some() {
            println!(
                "  {}",
                "Note: `--comment` applies only to new keys; existing item remark is preserved."
                    .yellow()
            );
        }
        if let Some(ref item) = existing {
            if let Some(ref r) = item.comment {
                println!("  Item remark (unchanged): {}", r.dimmed());
            }
        }
    }
    println!("  Operator  : {}", r.operator);
    println!();

    if !confirm("Proceed?", yes)? {
        println!("Cancelled.");
        return Ok(());
    }

    let req_comment = if is_new {
        comment
    } else {
        existing.as_ref().and_then(|e| e.comment.clone())
    };

    let req = UpdateItemRequest {
        key: key.into(),
        value: value.into(),
        comment: req_comment,
        data_change_last_modified_by: r.operator.clone(),
        data_change_created_by: Some(r.operator.clone()),
    };
    c.update_item(ns, key, &req, true)?;
    println!("{}", "Done.".green().bold());
    Ok(())
}
