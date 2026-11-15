//! `create_feed` instruction tests (Mollusk).

mod setup;

use {
    atlas_push_oracle_interface::{
        discriminator,
        error::PushOracleError,
        event::FEED_CREATED,
        instruction::CREATE_FEED,
        state::{Config, Feed, Pod},
        DESCRIPTION_LEN, FEED_ID_LEN,
    },
    mollusk_svm::{program::keyed_account_for_system_program, result::InstructionResult},
    setup::*,
    solana_account::Account,
    solana_address::Address,
    solana_instruction::AccountMeta,
};

const OWNER: Address = Address::new_from_array([0x11; 32]);
const ADMIN: Address = Address::new_from_array([0x22; 32]);
/// Starting balance of the Admin, enough to pay the Feed rent.
const ADMIN_LAMPORTS: u64 = 10_000_000_000;
const FEED_ID: [u8; FEED_ID_LEN] = [0, 0, 0, 42];
const DECIMALS: u8 = 18;

// Account positions in `create_feed`.
const ADMIN_INDEX: usize = 0;
const CONFIG_INDEX: usize = 1;
const FEED_INDEX: usize = 2;
const SYSTEM_PROGRAM_INDEX: usize = 3;

impl Case {
    /// A `create_feed` call by `ADMIN` for `feed_id` with `description`.
    fn create_feed_call(feed_id: [u8; FEED_ID_LEN], description: &[u8]) -> Self {
        let mut data = vec![CREATE_FEED];
        data.extend_from_slice(&feed_id);
        data.push(DECIMALS);
        data.push(description.len() as u8);
        data.extend_from_slice(description);
        let (system_program_id, system_program_account) = keyed_account_for_system_program();
        Self {
            data,
            metas: vec![
                AccountMeta::new(ADMIN, true),
                AccountMeta::new_readonly(config_address(), false),
                AccountMeta::new(feed_address(feed_id), false),
                AccountMeta::new_readonly(system_program_id, false),
            ],
            accounts: vec![
                (ADMIN, system_account(ADMIN_LAMPORTS)),
                (config_address(), config_account(OWNER, &[ADMIN], &[])),
                (feed_address(feed_id), Account::default()),
                (system_program_id, system_program_account),
            ],
        }
    }

    /// A valid call creating `FEED_ID` with a short description.
    fn valid_create() -> Self {
        Self::create_feed_call(FEED_ID, b"BTC/USD")
    }
}

/// Expected `FEED_CREATED` event.
fn expected_event(feed_id: [u8; FEED_ID_LEN], description: &[u8]) -> Vec<u8> {
    let mut event = vec![FEED_CREATED];
    event.extend_from_slice(&feed_id);
    event.push(DECIMALS);
    event.push(description.len() as u8);
    event.extend_from_slice(description);
    event
}

/// Asserts `feed_id` was created with `description`, all other fields zero.
fn assert_feed_created(result: &InstructionResult, feed_id: [u8; FEED_ID_LEN], description: &[u8]) {
    let feed = resulting_account(result, &feed_address(feed_id));
    assert_eq!(feed.owner, PROGRAM_ID);
    assert_eq!(feed.data.len(), Feed::LEN);
    let state = feed_state(&feed);
    assert_eq!(state.discriminator, discriminator::FEED);
    assert_eq!(state.feed_id, feed_id);
    assert_eq!(state.decimals, DECIMALS);
    let mut padded = [0u8; DESCRIPTION_LEN];
    padded[..description.len()].copy_from_slice(description);
    assert_eq!(state.description, padded);
    assert_eq!(state.aggregated_ts(), 0);
    assert_eq!(state.price(), 0);
    assert_eq!(state.onchain_ts(), 0);
    assert_eq!(state.onchain_slot(), 0);
    assert_eq!(state.reserved, [0; 32]);
}

#[test]
fn creates_feed_with_decimals_and_description() {
    let mollusk = mollusk();
    let result = Case::valid_create().run(&mollusk);
    assert_ok(&result);
    assert_feed_created(&result, FEED_ID, b"BTC/USD");

    let rent = mollusk.sysvars.rent.minimum_balance(Feed::LEN);
    assert_eq!(
        resulting_account(&result, &feed_address(FEED_ID)).lamports,
        rent
    );
    // The Admin pays the full rent.
    assert_eq!(
        resulting_account(&result, &ADMIN).lamports,
        ADMIN_LAMPORTS - rent
    );

    assert_eq!(
        take_events(&mollusk),
        vec![expected_event(FEED_ID, b"BTC/USD")]
    );
    println!("create_feed CU: {}", result.compute_units_consumed);
}

#[test]
fn creates_feed_with_empty_description() {
    let mollusk = mollusk();
    let result = Case::create_feed_call(FEED_ID, b"").run(&mollusk);
    assert_ok(&result);
    assert_feed_created(&result, FEED_ID, b"");
    assert_eq!(take_events(&mollusk), vec![expected_event(FEED_ID, b"")]);
}

#[test]
fn creates_feed_with_16_byte_description() {
    let description = b"0123456789ABCDEF";
    let mollusk = mollusk();
    let result = Case::create_feed_call(FEED_ID, description).run(&mollusk);
    assert_ok(&result);
    assert_feed_created(&result, FEED_ID, description);
    assert_eq!(
        take_events(&mollusk),
        vec![expected_event(FEED_ID, description)]
    );
}

#[test]
fn creates_feed_with_zero_feed_id() {
    let result = Case::create_feed_call([0; FEED_ID_LEN], b"ZERO").run(&mollusk());
    assert_ok(&result);
    assert_feed_created(&result, [0; FEED_ID_LEN], b"ZERO");
}

#[test]
fn tops_up_prefunded_feed_to_rent_exemption() {
    let mut case = Case::valid_create();
    case.accounts[FEED_INDEX].1 = system_account(1_000);
    let mollusk = mollusk();
    let result = case.run(&mollusk);
    assert_ok(&result);
    assert_feed_created(&result, FEED_ID, b"BTC/USD");
    let rent = mollusk.sysvars.rent.minimum_balance(Feed::LEN);
    assert_eq!(
        resulting_account(&result, &feed_address(FEED_ID)).lamports,
        rent
    );
    // The Admin pays only the shortfall.
    assert_eq!(
        resulting_account(&result, &ADMIN).lamports,
        ADMIN_LAMPORTS - (rent - 1_000)
    );
}

#[test]
fn accepts_admin_in_any_slot() {
    let mut case = Case::valid_create();
    case.accounts[CONFIG_INDEX].1 = config_account(OWNER, &[Address::new_unique(), ADMIN], &[]);
    assert_ok(&case.run(&mollusk()));
}

#[test]
fn rejects_data_shorter_than_7_bytes() {
    let mut case = Case::create_feed_call(FEED_ID, b"");
    case.data.pop();
    case.expect_err(PushOracleError::InvalidInstructionDataLength);
}

#[test]
fn rejects_description_longer_than_16_bytes() {
    let case = Case::create_feed_call(FEED_ID, b"0123456789ABCDEFG");
    case.expect_err(PushOracleError::DescriptionTooLong);
}

#[test]
fn rejects_too_long_desc_len_before_checking_data_length() {
    let mut case = Case::create_feed_call(FEED_ID, b"");
    // With an empty description the last byte is `desc_len`.
    *case
        .data
        .last_mut()
        .expect("Failed to get desc_len, data is empty") = u8::MAX;
    case.expect_err(PushOracleError::DescriptionTooLong);
}

#[test]
fn rejects_data_length_not_matching_description_length() {
    let mut case = Case::valid_create();
    case.data.push(0);
    case.expect_err(PushOracleError::InvalidInstructionDataLength);

    case = Case::valid_create();
    case.data.pop();
    case.expect_err(PushOracleError::InvalidInstructionDataLength);
}

#[test]
fn rejects_fewer_than_four_accounts() {
    let mut case = Case::valid_create();
    case.metas.pop();
    case.accounts.pop();
    case.expect_err(PushOracleError::InvalidAccountCount);
}

#[test]
fn rejects_more_than_four_accounts() {
    let mut case = Case::valid_create();
    let extra = Address::new_unique();
    case.metas.push(AccountMeta::new_readonly(extra, false));
    case.accounts.push((extra, system_account(1)));
    case.expect_err(PushOracleError::InvalidAccountCount);
}

#[test]
fn rejects_admin_that_did_not_sign() {
    let mut case = Case::valid_create();
    case.metas[ADMIN_INDEX].is_signer = false;
    case.expect_err(PushOracleError::MissingSignature);
}

#[test]
fn rejects_readonly_admin() {
    let mut case = Case::valid_create();
    case.metas[ADMIN_INDEX].is_writable = false;
    case.expect_err(PushOracleError::AccountNotWritable);
}

#[test]
fn rejects_readonly_feed_account() {
    let mut case = Case::valid_create();
    case.metas[FEED_INDEX].is_writable = false;
    case.expect_err(PushOracleError::AccountNotWritable);
}

#[test]
fn rejects_wrong_system_program_address() {
    let mut case = Case::valid_create();
    case.replace(
        SYSTEM_PROGRAM_INDEX,
        Address::new_unique(),
        system_account(1),
    );
    case.expect_err(PushOracleError::InvalidSystemProgram);
}

#[test]
fn rejects_config_not_owned_by_program() {
    let mut case = Case::valid_create();
    case.accounts[CONFIG_INDEX].1.owner = solana_sdk_ids::system_program::id();
    case.expect_err(PushOracleError::InvalidConfigAccount);
}

#[test]
fn rejects_config_with_wrong_data_length() {
    let mut case = Case::valid_create();
    case.accounts[CONFIG_INDEX].1.data.push(0);
    case.expect_err(PushOracleError::InvalidConfigAccount);
}

#[test]
fn rejects_config_with_wrong_discriminator() {
    let mut case = Case::valid_create();
    case.accounts[CONFIG_INDEX].1.data[0] = 0;
    case.expect_err(PushOracleError::InvalidConfigAccount);
}

#[test]
fn rejects_owner_that_is_not_admin() {
    // The Owner is not an Admin unless granted the role.
    let mut case = Case::valid_create();
    case.replace(ADMIN_INDEX, OWNER, system_account(ADMIN_LAMPORTS));
    case.expect_err(PushOracleError::NotAdmin);
}

#[test]
fn rejects_reporter_that_is_not_admin() {
    let reporter = Address::new_unique();
    let mut case = Case::valid_create();
    case.accounts[CONFIG_INDEX].1 = config_account(OWNER, &[ADMIN], &[reporter]);
    case.replace(ADMIN_INDEX, reporter, system_account(ADMIN_LAMPORTS));
    case.expect_err(PushOracleError::NotAdmin);
}

#[test]
fn rejects_admin_in_slot_beyond_admin_count() {
    let mut case = Case::valid_create();
    let config = &mut case.accounts[CONFIG_INDEX].1;
    *config = config_account(OWNER, &[Address::new_unique(), ADMIN], &[]);
    // ADMIN stays in the second slot, but only the first slot counts.
    Config::from_bytes_mut(&mut config.data)
        .expect("Failed to view Config data, wrong length")
        .admin_count = 1;
    case.expect_err(PushOracleError::NotAdmin);
}

#[test]
fn rejects_feed_at_random_address() {
    let mut case = Case::valid_create();
    case.replace(FEED_INDEX, Address::new_unique(), Account::default());
    case.expect_err(PushOracleError::InvalidFeedAddress);
}

#[test]
fn rejects_feed_at_non_canonical_pda() {
    let mut case = Case::valid_create();
    case.replace(
        FEED_INDEX,
        non_canonical_pda(&[&FEED_ID], &PROGRAM_ID),
        Account::default(),
    );
    case.expect_err(PushOracleError::InvalidFeedAddress);
}

#[test]
fn rejects_feed_pda_of_another_feed_id() {
    let mut case = Case::valid_create();
    case.replace(
        FEED_INDEX,
        feed_address([1; FEED_ID_LEN]),
        Account::default(),
    );
    case.expect_err(PushOracleError::InvalidFeedAddress);
}

#[test]
fn rejects_creating_existing_feed() {
    let mollusk = mollusk();
    let first = Case::valid_create().run(&mollusk);
    assert_ok(&first);

    let mut case = Case::valid_create();
    case.accounts[FEED_INDEX].1 = resulting_account(&first, &feed_address(FEED_ID));
    case.expect_err(PushOracleError::FeedAlreadyExists);
}

#[test]
fn rejects_creating_closed_feed() {
    let mut case = Case::valid_create();
    case.accounts[FEED_INDEX].1 = closed_feed_account();
    case.expect_err(PushOracleError::FeedClosed);
}
