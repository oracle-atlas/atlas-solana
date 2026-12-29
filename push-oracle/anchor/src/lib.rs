//! Anchor 1.x adapter for Atlas Push Oracle price feeds.
//!
//! [`AtlasFeed`] is used as `Account<'info, AtlasFeed>` in an accounts struct.
//! Loading it checks that the account is owned by the Atlas Push Oracle
//! program and is a Feed that has not been closed. The feed ID is checked when
//! reading the price, since Anchor loads accounts without parameters.
//!
//! ```ignore
//! use {anchor_lang::prelude::*, atlas_push_oracle_anchor::{AtlasFeed, FeedId}};
//!
//! const BTC_USD: FeedId = FeedId::new(1);
//! /// Maximum age of the price since its aggregation, in seconds.
//! const MAX_AGE: u64 = 120;
//!
//! #[derive(Accounts)]
//! pub struct ReadPrice<'info> {
//!     pub btc_feed: Account<'info, AtlasFeed>,
//! }
//!
//! pub fn read_price(ctx: Context<ReadPrice>) -> Result<()> {
//!     let price = ctx.accounts.btc_feed.price_no_older_than(&Clock::get()?, MAX_AGE, BTC_USD)?;
//!     // Real price: price.value / 10^price.decimals
//!     Ok(())
//! }
//! ```
//!
//! Uses the Solana 3.x crates by default. Programs on Solana 4.x enable the
//! `solana-v4` feature instead, with `default-features = false`.

mod atlas_feed;

pub use {
    atlas_feed::AtlasFeed,
    atlas_push_oracle_sdk::{FeedId, FeedPrice, SdkError, PROGRAM_ID},
};
