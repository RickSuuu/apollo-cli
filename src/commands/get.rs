use anyhow::Result;

use crate::cli::Cli;
use crate::client::ApolloClient;
use crate::models::ConfigItem;
use crate::output;

use super::resolve;

pub fn cmd_get(cli: &Cli, ns: &str, key: Option<&str>, keys: Option<&str>) -> Result<()> {
    let r = resolve(cli, None)?;
    let c = ApolloClient::new(&r);

    match (key, keys) {
        (Some(k), _) => {
            let item = c.get_item(ns, k)?;
            output::single_item(&item, &cli.format);
        }
        (None, Some(ks)) => {
            let want: Vec<&str> = ks.split(',').map(str::trim).collect();
            let info = c.get_namespace(ns)?;
            let filtered: Vec<&ConfigItem> =
                info.items.iter().filter(|i| want.contains(&i.key.as_str())).collect();
            output::item_refs(&filtered, &cli.format);
        }
        (None, None) => {
            let info = c.get_namespace(ns)?;
            output::items(&info.items, &cli.format);
        }
    }
    Ok(())
}
