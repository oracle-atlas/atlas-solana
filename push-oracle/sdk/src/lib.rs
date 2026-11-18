//! Consumer SDK for Atlas Push Oracle price feeds.
//!
//! Reads Feed accounts directly, without CPI. It takes the account's owner and
//! data as bytes and depends on no Solana framework crate, so it works with
//! Pinocchio, `solana-program`, Anchor and off chain.
//!
//! ```
//! use atlas_push_oracle_sdk::{FeedAccount, FeedId, FeedPrice, SdkError};
//!
//! fn btc_price(account_owner: &[u8; 32], data: &[u8], now: i64) -> Result<FeedPrice, SdkError> {
//!     let feed = FeedAccount::load(account_owner, data, FeedId::new(1))?;
//!     // At most 120 seconds old, real price = value / 10^decimals
//!     feed.price_no_older_than(now, 120)
//! }
//! ```
//!
//! `account_owner` must be the owner recorded in the account you read. Passing
//! the Atlas program ID instead voids the owner check.
#![no_std]

mod error;
mod feed_account;
mod feed_id;

pub use {
    atlas_push_oracle_interface::program_id::ID as PROGRAM_ID,
    error::SdkError,
    feed_account::{FeedAccount, FeedPrice},
    feed_id::FeedId,
};

#[cfg(feature = "client")]
mod client;
#[cfg(feature = "client")]
pub use client::feed_address;
