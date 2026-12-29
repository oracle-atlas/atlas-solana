//! Example `solana-program` program reading the BTC/USD price of the Atlas Push
//! Oracle with `atlas-push-oracle-sdk`.
//!
//! Its one instruction takes the BTC/USD Feed account and returns the price as
//! return data: `value` (i128 little-endian) then `decimals` (u8).
//!
//! SBF-only: compiles to an empty crate on host targets.
#![cfg(target_os = "solana")]

use {
    atlas_push_oracle_sdk::{FeedAccount, FeedId, SdkError},
    solana_program::{
        account_info::AccountInfo,
        entrypoint,
        entrypoint::ProgramResult,
        program::set_return_data,
        program_error::ProgramError,
        pubkey::Pubkey,
        sysvar::{clock::Clock, Sysvar},
    },
};

/// The only feed this program accepts, fixed so callers cannot pass another.
const BTC_USD: FeedId = FeedId::new(1024);
/// Maximum age of the price since its aggregation, in seconds.
const MAX_AGE: u64 = 120;

entrypoint!(process_instruction);

fn process_instruction(
    _program_id: &Pubkey,
    accounts: &[AccountInfo],
    _data: &[u8],
) -> ProgramResult {
    let [feed_account, ..] = accounts else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };
    let data = feed_account.try_borrow_data()?;
    let now = Clock::get()?.unix_timestamp;

    // The owner MUST be read from the account itself !!!
    // Passing the Atlas program ID instead makes the owner check always pass,
    // so an account forged with Feed data would be accepted as the real Feed.
    let feed =
        FeedAccount::load(&feed_account.owner.to_bytes(), &data, BTC_USD).map_err(sdk_error)?;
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
