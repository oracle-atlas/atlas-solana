//! Read-only commands printing the program's accounts.

use {
    crate::{instruction::config_address, PROGRAM_ID},
    anyhow::{bail, Context, Result},
    atlas_push_oracle_interface::{
        discriminator,
        state::{Config, Pod},
        ADDRESS_LEN,
    },
    atlas_push_oracle_sdk::{feed_address, FeedAccount, FeedId, SdkError},
    solana_address::Address,
    solana_rpc_client::rpc_client::RpcClient,
};

/// Prints the Config's Owner, Admins and Reporters.
pub fn show_config(rpc: &RpcClient) -> Result<()> {
    let address = config_address();
    let Some(account) = rpc
        .get_account_with_commitment(&address, rpc.commitment())
        .with_context(|| format!("Failed to read the Config account {address}"))?
        .value
    else {
        bail!("The Config does not exist, run `init` first, no account at {address}");
    };
    if account.owner != PROGRAM_ID {
        bail!("The Config account {address} is not owned by the program");
    }
    let Some(config) = Config::from_bytes(&account.data) else {
        bail!("The Config account {address} has an unexpected length");
    };
    if config.discriminator != discriminator::CONFIG {
        bail!("The Config account {address} has the wrong discriminator");
    }
    let Some(admins) = config.admins.get(..config.admin_count as usize) else {
        bail!("The Config account {address} has an unexpected Admin count");
    };
    let Some(reporters) = config.reporters.get(..config.reporter_count as usize) else {
        bail!("The Config account {address} has an unexpected Reporter count");
    };
    println!("Config       {address}");
    println!("Owner        {}", Address::new_from_array(config.owner));
    print_addresses("Admins", admins);
    print_addresses("Reporters", reporters);
    Ok(())
}

/// Prints a Feed's price, timestamps and description.
pub fn show_feed(rpc: &RpcClient, feed_id: FeedId) -> Result<()> {
    let address = feed_address(feed_id);
    let Some(account) = rpc
        .get_account_with_commitment(&address, rpc.commitment())
        .with_context(|| format!("Failed to read the Feed account {address}"))?
        .value
    else {
        bail!("Feed {feed_id} does not exist, no account at {address}");
    };
    let feed = FeedAccount::load(account.owner.as_array(), &account.data, feed_id)
        .with_context(|| format!("Failed to load the Feed account {address}"))?;
    println!("Feed         {address}");
    println!("Feed ID      {feed_id}");
    println!(
        "Description  {}",
        feed.description().unwrap_or("<not UTF-8>")
    );
    let price = match feed.price_ignoring_age() {
        Ok(price) => price,
        Err(SdkError::NeverUpdated) => {
            println!("Price        never updated");
            return Ok(());
        }
        Err(error) => bail!("Failed to read the price of the Feed {address}: {error}"),
    };
    println!(
        "Price        {} (value {}, decimals {})",
        decimal_price(price.value, price.decimals),
        price.value,
        price.decimals
    );
    println!("Aggregated   {} (Unix seconds)", price.aggregated_ts);
    println!(
        "On chain     {} (Unix seconds), slot {}",
        price.onchain_ts, price.onchain_slot
    );
    Ok(())
}

/// `value / 10^decimals` written out exactly in decimal.
fn decimal_price(value: i128, decimals: u8) -> String {
    let decimals = decimals as usize;
    let digits = format!("{:0>width$}", value.unsigned_abs(), width = decimals + 1);
    let (integer, fraction) = digits.split_at(digits.len() - decimals);
    let sign = if value < 0 { "-" } else { "" };
    if fraction.is_empty() {
        format!("{sign}{integer}")
    } else {
        format!("{sign}{integer}.{fraction}")
    }
}

/// Prints `label (count)` followed by one address per line.
fn print_addresses(label: &str, addresses: &[[u8; ADDRESS_LEN]]) {
    println!("{label} ({})", addresses.len());
    for address in addresses {
        println!("             {}", Address::new_from_array(*address));
    }
}

#[cfg(test)]
mod tests {
    use super::decimal_price;

    #[test]
    fn writes_decimal_price() {
        for (value, decimals, expected) in [
            (12_345, 2, "123.45"),
            (5, 3, "0.005"),
            (-5, 3, "-0.005"),
            (100, 0, "100"),
            (0, 8, "0.00000000"),
            (i128::MIN, 18, "-170141183460469231731.687303715884105728"),
        ] {
            assert_eq!(
                decimal_price(value, decimals),
                expected,
                "{value} {decimals}"
            );
        }
    }
}
