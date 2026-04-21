mod delete;
mod get;
mod init;
mod publish;
mod set;
mod show;

use std::io::IsTerminal;

use anyhow::Result;

use crate::cli::{Cli, Commands};
use crate::client::ApolloClient;
use crate::config::Resolved;
use crate::error::AplError;
use crate::output;
use crate::upgrade;

pub fn execute(cli: Cli) -> Result<()> {
    match cli.command {
        Commands::Init {
            portal_url,
            token,
            env,
            app_id,
            cluster,
            operator,
            qps,
        } => init::cmd_init(portal_url, token, env, app_id, cluster, operator, qps),

        Commands::Show { ref field } => show::cmd_show(field.as_deref()),
        Commands::Upgrade => return upgrade::cmd_upgrade(),

        Commands::Envs => {
            let r = resolve(&cli, None)?;
            let c = ApolloClient::new(&r);
            let data = c.env_clusters()?;
            output::env_clusters(&data, &cli.format);
            Ok(())
        }

        Commands::Ns => {
            let r = resolve(&cli, None)?;
            let c = ApolloClient::new(&r);
            let data = c.list_namespaces()?;
            output::namespaces(&data, &cli.format);
            Ok(())
        }

        Commands::Get {
            ref namespace,
            ref key,
            ref keys,
        } => get::cmd_get(&cli, namespace, key.as_deref(), keys.as_deref()),

        Commands::Set {
            ref namespace,
            ref key,
            ref value,
            ref comment,
            ref operator,
            yes,
        } => set::cmd_set(
            &cli,
            namespace,
            key,
            value,
            comment.clone(),
            operator.as_deref(),
            yes,
        ),

        Commands::Delete {
            ref namespace,
            ref key,
            ref operator,
            yes,
        } => delete::cmd_delete(&cli, namespace, key, operator.as_deref(), yes),

        Commands::Publish {
            ref namespace,
            ref title,
            ref comment,
            ref operator,
            yes,
        } => publish::cmd_publish(
            &cli,
            namespace,
            title.clone(),
            comment.clone(),
            operator.as_deref(),
            yes,
        ),
    }
}

// ── shared helpers ─────────────────────────────────────────────

fn resolve(cli: &Cli, operator: Option<&str>) -> Result<Resolved> {
    Resolved::from_cli(
        cli.portal_url.as_deref(),
        cli.token.as_deref(),
        cli.env.as_deref(),
        cli.app_id.as_deref(),
        cli.cluster.as_deref(),
        operator,
        cli.qps,
    )
}

fn guard_pro_write(r: &Resolved) -> Result<()> {
    if r.is_pro() {
        return Err(AplError::ProWriteBlocked.into());
    }
    Ok(())
}

fn confirm(prompt: &str, yes: bool) -> Result<bool> {
    if yes {
        return Ok(true);
    }
    if !std::io::stdin().is_terminal() {
        return Err(AplError::ConfirmationRequired.into());
    }
    Ok(dialoguer::Confirm::new()
        .with_prompt(prompt)
        .default(false)
        .interact()?)
}
