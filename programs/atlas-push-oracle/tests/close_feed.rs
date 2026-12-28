//! `close_feed` instruction tests (Mollusk).

mod setup;

use {
    atlas_push_oracle_interface::{
        error::PushOracleError, event::FEED_CLOSED, instruction::CLOSE_FEED,
        state::CLOSED_FEED_LEN, FEED_ID_LEN,
    },
    mollusk_svm::{result::InstructionResult, Mollusk},
    setup::*,
    solana_account::Account,
    solana_address::Address,
    solana_instruction::AccountMeta,
};

const OWNER: Address = Address::new_from_array([0x11; 32]);
const RECIPIENT: Address = Address::new_from_array([0x44; 32]);
/// Starting balance of the recipient.
const RECIPIENT_LAMPORTS: u64 = 5_000_000;
const FEED_ID: [u8; FEED_ID_LEN] = [0, 0, 0, 42];
const OTHER_FEED_ID: [u8; FEED_ID_LEN] = [0, 0, 0, 43];

// Account positions in `close_feed`.
const OWNER_INDEX: usize = 0;
const CONFIG_INDEX: usize = 1;
const RENT_INDEX: usize = 2;
const FEED_INDEX: usize = 3;
const RECIPIENT_INDEX: usize = 4;

impl Case {
    /// A `close_feed` call by `OWNER` closing the Feed of `FEED_ID` and
    /// refunding `recipient`.
    fn close_feed_call(recipient: Address) -> Self {
        let mut data = vec![CLOSE_FEED];
        data.extend_from_slice(&FEED_ID);
        let (rent_id, rent_account) = mollusk().sysvars.keyed_account_for_rent_sysvar();
        let mut accounts = vec![
            (OWNER, system_account(0)),
            (config_address(), config_account(OWNER, &[], &[])),
            (rent_id, rent_account),
            (feed_address(FEED_ID), feed_account(FEED_ID, CLOCK_TS)),
        ];
        if recipient != OWNER {
            accounts.push((recipient, system_account(RECIPIENT_LAMPORTS)));
        }
        Self {
            data,
            metas: vec![
                AccountMeta::new_readonly(OWNER, true),
                AccountMeta::new_readonly(config_address(), false),
                AccountMeta::new_readonly(rent_id, false),
                AccountMeta::new(feed_address(FEED_ID), false),
                AccountMeta::new(recipient, false),
            ],
            accounts,
        }
    }

    /// A valid call refunding `RECIPIENT`.
    fn valid_close() -> Self {
        Self::close_feed_call(RECIPIENT)
    }
}

/// Minimum balance of the 1-byte closed record under the test Rent.
fn closed_record_minimum(mollusk: &Mollusk) -> u64 {
    mollusk.sysvars.rent.minimum_balance(CLOSED_FEED_LEN)
}

/// Expected `FEED_CLOSED` event.
fn expected_event(recipient: Address, refunded: u64) -> Vec<u8> {
    let mut event = vec![FEED_CLOSED];
    event.extend_from_slice(&FEED_ID);
    event.extend_from_slice(recipient.as_ref());
    event.extend_from_slice(&refunded.to_le_bytes());
    event
}

/// Asserts the Feed of `FEED_ID` is the closed record holding `lamports`.
fn assert_feed_closed(result: &InstructionResult, lamports: u64) {
    let feed = resulting_account(result, &feed_address(FEED_ID));
    assert_eq!(feed.owner, PROGRAM_ID);
    assert_eq!(feed.data, closed_feed_account().data);
    assert_eq!(feed.lamports, lamports);
}

#[test]
fn closes_feed_and_refunds_recipient() {
    let mollusk = mollusk();
    let result = Case::valid_close().run(&mollusk);
    assert_ok(&result);
    let kept = closed_record_minimum(&mollusk);
    let refunded = RENT_EXEMPT_LAMPORTS - kept;
    assert_feed_closed(&result, kept);
    assert_eq!(
        resulting_account(&result, &RECIPIENT).lamports,
        RECIPIENT_LAMPORTS + refunded
    );
    assert_eq!(
        take_events(&mollusk),
        vec![expected_event(RECIPIENT, refunded)]
    );
    println!("close_feed CU: {}", result.compute_units_consumed);
}

#[test]
fn refunds_owner_as_recipient() {
    let mollusk = mollusk();
    let result = Case::close_feed_call(OWNER).run(&mollusk);
    assert_ok(&result);
    let kept = closed_record_minimum(&mollusk);
    let refunded = RENT_EXEMPT_LAMPORTS - kept;
    assert_feed_closed(&result, kept);
    assert_eq!(resulting_account(&result, &OWNER).lamports, refunded);
    assert_eq!(take_events(&mollusk), vec![expected_event(OWNER, refunded)]);
}

#[test]
fn refunds_nothing_from_feed_holding_only_closed_record_minimum() {
    let mollusk = mollusk();
    let kept = closed_record_minimum(&mollusk);
    let mut case = Case::valid_close();
    case.accounts[FEED_INDEX].1.lamports = kept;
    let result = case.run(&mollusk);
    assert_ok(&result);
    assert_feed_closed(&result, kept);
    assert_eq!(
        resulting_account(&result, &RECIPIENT).lamports,
        RECIPIENT_LAMPORTS
    );
    assert_eq!(take_events(&mollusk), vec![expected_event(RECIPIENT, 0)]);
}

#[test]
fn refunds_nothing_from_feed_below_closed_record_minimum() {
    // Only after a rent increase: the Feed keeps its whole balance.
    let mollusk = mollusk();
    let kept = closed_record_minimum(&mollusk);
    let mut case = Case::valid_close();
    case.accounts[FEED_INDEX].1.lamports = kept - 1;
    let result = case.run(&mollusk);
    assert_ok(&result);
    assert_feed_closed(&result, kept - 1);
    assert_eq!(
        resulting_account(&result, &RECIPIENT).lamports,
        RECIPIENT_LAMPORTS
    );
    assert_eq!(take_events(&mollusk), vec![expected_event(RECIPIENT, 0)]);
}

#[test]
fn rejects_data_not_5_bytes() {
    let mut case = Case::valid_close();
    case.data.push(0);
    case.expect_err(PushOracleError::InvalidInstructionDataLength);

    case = Case::valid_close();
    case.data.pop();
    case.expect_err(PushOracleError::InvalidInstructionDataLength);
}

#[test]
fn rejects_fewer_than_five_accounts() {
    let mut case = Case::valid_close();
    case.metas.pop();
    case.accounts.pop();
    case.expect_err(PushOracleError::InvalidAccountCount);
}

#[test]
fn rejects_more_than_five_accounts() {
    let mut case = Case::valid_close();
    let extra = Address::new_unique();
    case.metas.push(AccountMeta::new_readonly(extra, false));
    case.accounts.push((extra, system_account(1)));
    case.expect_err(PushOracleError::InvalidAccountCount);
}

#[test]
fn rejects_owner_that_did_not_sign() {
    let mut case = Case::valid_close();
    case.metas[OWNER_INDEX].is_signer = false;
    case.expect_err(PushOracleError::MissingSignature);
}

#[test]
fn rejects_readonly_feed() {
    let mut case = Case::valid_close();
    case.metas[FEED_INDEX].is_writable = false;
    case.expect_err(PushOracleError::AccountNotWritable);
}

#[test]
fn rejects_readonly_recipient() {
    let mut case = Case::valid_close();
    case.metas[RECIPIENT_INDEX].is_writable = false;
    case.expect_err(PushOracleError::AccountNotWritable);
}

#[test]
fn rejects_wrong_rent_sysvar_address() {
    let mut case = Case::valid_close();
    let rent_account = case.accounts[RENT_INDEX].1.clone();
    case.replace(RENT_INDEX, Address::new_unique(), rent_account);
    case.expect_err(PushOracleError::InvalidRentSysvar);
}

#[test]
fn rejects_feed_being_closed_as_recipient() {
    let mut case = Case::valid_close();
    case.metas[RECIPIENT_INDEX].pubkey = feed_address(FEED_ID);
    // `RECIPIENT` is no longer used, so drop its account.
    case.accounts.pop();
    case.expect_err(PushOracleError::InvalidRecipient);
}

#[test]
fn rejects_config_as_recipient() {
    let mut case = Case::valid_close();
    case.metas[RECIPIENT_INDEX].pubkey = config_address();
    // `RECIPIENT` is no longer used, so drop its account.
    case.accounts.pop();
    case.expect_err(PushOracleError::InvalidRecipient);
}

#[test]
fn rejects_closed_feed_as_recipient() {
    let mut case = Case::valid_close();
    case.replace(
        RECIPIENT_INDEX,
        feed_address(OTHER_FEED_ID),
        closed_feed_account(),
    );
    case.expect_err(PushOracleError::InvalidRecipient);
}

#[test]
fn rejects_open_feed_as_recipient() {
    let mut case = Case::valid_close();
    case.replace(
        RECIPIENT_INDEX,
        feed_address(OTHER_FEED_ID),
        feed_account(OTHER_FEED_ID, CLOCK_TS),
    );
    case.expect_err(PushOracleError::InvalidRecipient);
}

#[test]
fn rejects_config_not_owned_by_program() {
    let mut case = Case::valid_close();
    case.accounts[CONFIG_INDEX].1.owner = solana_sdk_ids::system_program::id();
    case.expect_err(PushOracleError::InvalidConfigAccount);
}

#[test]
fn rejects_config_with_wrong_data_length() {
    let mut case = Case::valid_close();
    case.accounts[CONFIG_INDEX].1.data.push(0);
    case.expect_err(PushOracleError::InvalidConfigAccount);
}

#[test]
fn rejects_config_with_wrong_discriminator() {
    let mut case = Case::valid_close();
    case.accounts[CONFIG_INDEX].1.data[0] = 1;
    case.expect_err(PushOracleError::InvalidConfigAccount);
}

#[test]
fn rejects_admin_that_is_not_owner() {
    let admin = Address::new_unique();
    let mut case = Case::valid_close();
    case.accounts[CONFIG_INDEX].1 = config_account(OWNER, &[admin], &[]);
    case.replace(OWNER_INDEX, admin, system_account(0));
    case.expect_err(PushOracleError::NotOwner);
}

#[test]
fn rejects_non_owner_before_checking_feed() {
    // The Feed is also already closed.
    let mut case = Case::valid_close();
    case.replace(OWNER_INDEX, Address::new_unique(), system_account(0));
    case.accounts[FEED_INDEX].1 = closed_feed_account();
    case.expect_err(PushOracleError::NotOwner);
}

#[test]
fn rejects_feed_not_yet_created() {
    // The Feed PDA holds no account yet: system owned, no data.
    let mut case = Case::valid_close();
    case.accounts[FEED_INDEX].1 = Account::default();
    case.expect_err(PushOracleError::InvalidFeedOwner);
}

#[test]
fn rejects_forged_feed_owned_by_another_program() {
    // Same layout and feed ID as a real Feed, at an address another program owns.
    let mut account = feed_account(FEED_ID, CLOCK_TS);
    account.owner = Address::new_unique();
    let mut case = Case::valid_close();
    case.replace(FEED_INDEX, Address::new_unique(), account);
    case.expect_err(PushOracleError::InvalidFeedOwner);
}

#[test]
fn rejects_90_byte_zeroed_account_someone_else_created_for_program() {
    // A 90-byte zeroed account owned by this program, at a non-PDA address.
    // Its feed ID is 0, so it would pass the feed ID check for feed 0.
    let mut account = feed_account(FEED_ID, CLOCK_TS);
    account.data = vec![0; account.data.len()];
    let mut case = Case::valid_close();
    case.data[1..].copy_from_slice(&[0; FEED_ID_LEN]);
    case.replace(FEED_INDEX, Address::new_unique(), account);
    case.expect_err(PushOracleError::InvalidFeedDiscriminator);
}

#[test]
fn rejects_1_byte_zeroed_account_someone_else_created_for_program() {
    // Same owner and length as a closed record, but not its discriminator.
    let mut account = closed_feed_account();
    account.data = vec![0];
    let mut case = Case::valid_close();
    case.replace(FEED_INDEX, Address::new_unique(), account);
    case.expect_err(PushOracleError::InvalidFeedDiscriminator);
}

#[test]
fn rejects_closing_closed_feed() {
    let mut case = Case::valid_close();
    case.accounts[FEED_INDEX].1 = closed_feed_account();
    case.expect_err(PushOracleError::FeedClosed);
}

#[test]
fn rejects_feed_with_wrong_data_length() {
    let mut case = Case::valid_close();
    case.accounts[FEED_INDEX].1.data.push(0);
    case.expect_err(PushOracleError::InvalidFeedDataLength);
}

#[test]
fn rejects_0_byte_account_someone_else_created_for_program() {
    // No data to read: the length check must reject it first.
    let mut account = closed_feed_account();
    account.data = Vec::new();
    let mut case = Case::valid_close();
    case.replace(FEED_INDEX, Address::new_unique(), account);
    case.expect_err(PushOracleError::InvalidFeedDataLength);
}

#[test]
fn rejects_config_passed_as_feed() {
    let mut case = Case::valid_close();
    case.metas[FEED_INDEX] = AccountMeta::new(config_address(), false);
    // The Feed's own account is no longer referenced.
    case.accounts.remove(FEED_INDEX);
    case.expect_err(PushOracleError::InvalidFeedDataLength);
}

#[test]
fn rejects_feed_of_another_feed_id() {
    // The Feed of OTHER_FEED_ID is passed for FEED_ID.
    let mut case = Case::valid_close();
    case.replace(
        FEED_INDEX,
        feed_address(OTHER_FEED_ID),
        feed_account(OTHER_FEED_ID, CLOCK_TS),
    );
    case.expect_err(PushOracleError::FeedIdMismatch);
}
