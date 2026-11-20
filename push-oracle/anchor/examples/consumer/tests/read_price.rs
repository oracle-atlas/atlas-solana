//! Tests of the example instruction reading the BTC/USD price.

use {
    atlas_push_oracle_anchor_consumer::ID,
    atlas_push_oracle_interface::{
        discriminator, program_id,
        state::{Feed, Pod},
        TIMESTAMP_LEN,
    },
    atlas_push_oracle_sdk::{feed_address, FeedId, SdkError},
    mollusk_svm::{result::Check, Mollusk},
    solana_account::Account,
    solana_address::Address,
    solana_instruction::{AccountMeta, Instruction},
    solana_program_error::ProgramError,
};

/// The address declared by the example program, as Anchor requires.
const PROGRAM_ID: Address = Address::new_from_array(ID.to_bytes());
const BTC_USD: FeedId = FeedId::new(1024);
const MAX_AGE: u64 = 120;
const CLOCK_TS: u64 = 1_800_000_000;
const VALUE: i128 = 9_500_000_000_000;
const DECIMALS: u8 = 8;
const LAMPORTS: u64 = 1_000_000_000;
/// Anchor's instruction discriminator of `read_price`, the first 8 bytes of
/// SHA-256("global:read_price").
const READ_PRICE_DISCRIMINATOR: [u8; 8] = [0x76, 0x79, 0x33, 0x55, 0xdf, 0x75, 0xd1, 0x7c];
/// Anchor's `AccountOwnedByWrongProgram` error code.
const ACCOUNT_OWNED_BY_WRONG_PROGRAM: u32 = 3007;
/// Anchor's `AccountNotEnoughKeys` error code.
const ACCOUNT_NOT_ENOUGH_KEYS: u32 = 3005;

#[test]
fn returns_fresh_price() {
    let (address, account) = btc_usd_feed(MAX_AGE);
    let mut expected = VALUE.to_le_bytes().to_vec();
    expected.push(DECIMALS);
    mollusk().process_and_validate_instruction(
        &read_price(address),
        &[(address, account)],
        &[Check::success(), Check::return_data(&expected)],
    );
}

#[test]
fn rejects_stale_price() {
    let (address, account) = btc_usd_feed(MAX_AGE + 1);
    expect_error(
        read_price(address),
        &[(address, account)],
        SdkError::PriceTooOld.code(),
    );
}

#[test]
fn rejects_never_updated_feed() {
    let address = feed_address(BTC_USD);
    let account = feed_account(BTC_USD, 0);
    expect_error(
        read_price(address),
        &[(address, account)],
        SdkError::NeverUpdated.code(),
    );
}

#[test]
fn rejects_account_of_other_owner() {
    let (address, mut account) = btc_usd_feed(0);
    account.owner = Address::new_from_array([0x11; 32]);
    expect_error(
        read_price(address),
        &[(address, account)],
        ACCOUNT_OWNED_BY_WRONG_PROGRAM,
    );
}

#[test]
fn rejects_feed_of_other_feed_id() {
    let other = FeedId::new(2);
    let address = feed_address(other);
    let account = feed_account(other, CLOCK_TS);
    expect_error(
        read_price(address),
        &[(address, account)],
        SdkError::FeedIdMismatch.code(),
    );
}

#[test]
fn rejects_missing_feed_account() {
    let mut instruction = read_price(feed_address(BTC_USD));
    instruction.accounts.clear();
    expect_error(instruction, &[], ACCOUNT_NOT_ENOUGH_KEYS);
}

/// Asserts `instruction` fails with the custom error `code`.
fn expect_error(instruction: Instruction, accounts: &[(Address, Account)], code: u32) {
    mollusk().process_and_validate_instruction(
        &instruction,
        accounts,
        &[Check::err(ProgramError::Custom(code))],
    );
}

fn mollusk() -> Mollusk {
    let mut mollusk = Mollusk::new(&PROGRAM_ID, "atlas_push_oracle_anchor_consumer");
    mollusk.sysvars.clock.unix_timestamp = CLOCK_TS as i64;
    mollusk
}

/// The example instruction reading the Feed at `feed`.
fn read_price(feed: Address) -> Instruction {
    Instruction::new_with_bytes(
        PROGRAM_ID,
        &READ_PRICE_DISCRIMINATOR,
        vec![AccountMeta::new_readonly(feed, false)],
    )
}

/// A Feed account of `feed_id` owned by the Atlas program, holding the test
/// price aggregated at `aggregated_ts`, 0 meaning never updated.
fn feed_account(feed_id: FeedId, aggregated_ts: u64) -> Account {
    let mut data = vec![0; Feed::LEN];
    let feed = Feed::from_bytes_mut(&mut data).expect("Failed to view Feed data, wrong length");
    feed.discriminator = discriminator::FEED;
    feed.feed_id = feed_id.to_bytes();
    feed.decimals = DECIMALS;
    if aggregated_ts != 0 {
        feed.aggregated_ts
            .copy_from_slice(&aggregated_ts.to_le_bytes()[..TIMESTAMP_LEN]);
        feed.price = VALUE.to_le_bytes();
    }
    Account {
        lamports: LAMPORTS,
        data,
        owner: Address::new_from_array(program_id::ID),
        executable: false,
        rent_epoch: 0,
    }
}

/// The BTC/USD Feed at its address, aggregated `age` seconds before the Clock.
fn btc_usd_feed(age: u64) -> (Address, Account) {
    (feed_address(BTC_USD), feed_account(BTC_USD, CLOCK_TS - age))
}
