use anyhow::Result;
use colored::Colorize;

use crate::cli::Cli;
use crate::client::ApolloClient;

use super::{confirm, guard_pro_write, resolve};

pub fn cmd_delete(
    cli: &Cli,
    ns: &str,
    key: &str,
    operator: Option<&str>,
    yes: bool,
) -> Result<()> {
    let r = resolve(cli, operator)?;
    guard_pro_write(&r)?;
    let c = ApolloClient::new(&r);

    let existing = c.try_get_item(ns, key)?;
    if existing.is_none() {
        println!("Key \"{}\" not found in namespace \"{}\". Nothing to delete.", key, ns);
        return Ok(());
    }
    let item = existing.unwrap();

    println!();
    println!("  {} configuration", "DELETE".red().bold());
    println!("  Env       : {}", r.env);
    println!("  App       : {}", r.app_id);
    println!("  Namespace : {}", ns);
    println!("  Key       : {}", key);
    println!("  Value     : {}", item.value.dimmed());
    println!("  Operator  : {}", r.operator);
    println!();

    if !confirm("This cannot be undone. Proceed?", yes)? {
        println!("Cancelled.");
        return Ok(());
    }

    c.delete_item(ns, key, &r.operator)?;
    println!("{}", "Deleted.".green().bold());
    Ok(())
}
