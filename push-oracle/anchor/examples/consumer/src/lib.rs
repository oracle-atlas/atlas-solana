//! Example Anchor program reading the BTC/USD price of the Atlas Push Oracle
//! with `atlas-push-oracle-anchor`.
//!
//! Its one instruction takes the BTC/USD Feed account and returns the price as
//! return data: `value` (i128 little-endian) then `decimals` (u8).

use {
    anchor_lang::prelude::*,
    atlas_push_oracle_anchor::{AtlasFeed, FeedId},
};

// Example address, the program is not deployed
declare_id!("6iRj7eWeJeMA7KvtErw38Cj6cVgkR1Wu54SahNUArCcb");

/// The only feed this program accepts, fixed so callers cannot pass another.
const BTC_USD: FeedId = FeedId::new(1024);
/// Maximum age of the price since its aggregation, in seconds.
const MAX_AGE: u64 = 120;

#[program]
pub mod atlas_push_oracle_anchor_consumer {
    use super::*;

    pub fn read_price(ctx: Context<ReadPrice>) -> Result<Price> {
        let price = ctx
            .accounts
            .btc_feed
            .price_no_older_than(&Clock::get()?, MAX_AGE, BTC_USD)?;
        Ok(Price {
            value: price.value,
            decimals: price.decimals,
        })
    }
}

#[derive(Accounts)]
pub struct ReadPrice<'info> {
    /// The BTC/USD Feed, checked by `Account` to be a Feed of the Atlas program.
    pub btc_feed: Account<'info, AtlasFeed>,
}

#[derive(AnchorSerialize, AnchorDeserialize)]
pub struct Price {
    pub value: i128,
    pub decimals: u8,
}
