//! Example Pinocchio program reading the BTC/USD price of the Atlas Push Oracle
//! with `atlas-push-oracle-sdk`.
//!
//! Its one instruction takes the BTC/USD Feed account and returns the price as
//! return data: `value` (i128 little-endian) then `decimals` (u8).
//!
//! SBF-only: compiles to an empty crate on host targets.
#![cfg(target_os = "solana")]
#![no_std]

use {
    atlas_push_oracle_sdk::{FeedAccount, FeedId, SdkError},
    pinocchio::{
        cpi::set_return_data,
        error::ProgramError,
        no_allocator, nostd_panic_handler, program_entrypoint,
        sysvars::{clock::Clock, Sysvar},
        AccountView, Address, ProgramResult,
    },
};

/// The only feed this program accepts, fixed so callers cannot pass another.
const BTC_USD: FeedId = FeedId::new(1024);
/// Oldest price accepted, in seconds. Feeds are pushed at most once a minute.
const MAX_AGE: u64 = 120;

program_entrypoint!(process_instruction);
no_allocator!();
nostd_panic_handler!();

fn process_instruction(
    _program_id: &Address,
    accounts: &mut [AccountView],
    _data: &[u8],
) -> ProgramResult {
    let [feed_account, ..] = accounts else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };
    let data = feed_account.try_borrow()?;
    let now = Clock::get()?.unix_timestamp;

    // The owner MUST be read from the account itself !!!
    // Passing the Atlas program ID instead makes the owner check always pass,
    // so an account forged with Feed data would be accepted as the real Feed.
    let feed =
        FeedAccount::load(feed_account.owner().as_array(), &data, BTC_USD).map_err(sdk_error)?;
    let price = feed.price_no_older_than(now, MAX_AGE).map_err(sdk_error)?;

    let mut return_data = [0; 17];
    return_data[..16].copy_from_slice(&price.value.to_le_bytes());
    return_data[16] = price.decimals;
    set_return_data(&return_data);
    Ok(())
}

/// Fails the instruction with the SDK error's code.
fn sdk_error(error: SdkError) -> ProgramError {
    ProgramError::Custom(error.code())
}
