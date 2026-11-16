//! `update_prices` instruction tests (Mollusk).

mod setup;

use {
    atlas_push_oracle_interface::{
        discriminator,
        error::PushOracleError,
        event::PRICES_UPDATED,
        instruction::UPDATE_PRICES,
        state::{Config, Feed, Pod},
        DESCRIPTION_LEN, FEED_ID_LEN, TIMESTAMP_LEN,
    },
    mollusk_svm::result::InstructionResult,
    setup::*,
    solana_account::Account,
    solana_address::Address,
    solana_instruction::AccountMeta,
};

const OWNER: Address = Address::new_from_array([0x11; 32]);
const REPORTER: Address = Address::new_from_array([0x33; 32]);
const FEED_A: [u8; FEED_ID_LEN] = [0, 0, 0, 1];
const FEED_B: [u8; FEED_ID_LEN] = [0, 0, 0, 2];
const FEED_C: [u8; FEED_ID_LEN] = [0, 0, 0, 3];
/// Aggregated timestamp stored in the Feeds before the call.
const STORED_TS: u64 = CLOCK_TS - 60;
/// Aggregated timestamp of a valid update.
const NEW_TS: u64 = CLOCK_TS;
const NEW_PRICE: i128 = 65_000 * 10i128.pow(18);
/// Largest batch in theory, set by the account limit. A transaction locks at
/// most 64 accounts: Reporter, Config, Clock, the program and 60 Feeds. The
/// instruction data is then 2 + 60 × 26 = 1,562 bytes, and the whole v1
/// transaction about 3.8 KB, within its 4,096-byte limit. Legacy and v0
/// transactions (1,232 bytes) hold far fewer. Not yet confirmed by a
/// transaction-level test.
const LARGEST_BATCH: usize = 60;

// Account positions in `update_prices`.
const REPORTER_INDEX: usize = 0;
const CONFIG_INDEX: usize = 1;
const CLOCK_INDEX: usize = 2;
const FIRST_FEED_INDEX: usize = 3;

/// One batch entry.
#[derive(Clone, Copy)]
struct Update {
    feed_id: [u8; FEED_ID_LEN],
    aggregated_ts: u64,
    price: i128,
}

impl Update {
    fn new(feed_id: [u8; FEED_ID_LEN], aggregated_ts: u64, price: i128) -> Self {
        Self {
            feed_id,
            aggregated_ts,
            price,
        }
    }

    /// Appends `feed_id(4) | aggregated_ts(6) | price(16)` to `data`.
    fn encode_into(self, data: &mut Vec<u8>) {
        data.extend_from_slice(&self.feed_id);
        data.extend_from_slice(&u48_bytes(self.aggregated_ts));
        data.extend_from_slice(&self.price.to_le_bytes());
    }
}

/// The `n`-th feed ID (`n` big-endian), for batches of many feeds.
fn feed_id_of(n: usize) -> [u8; FEED_ID_LEN] {
    (n as u32).to_be_bytes()
}

impl Case {
    /// An `update_prices` call by `REPORTER` with `updates`. Each Feed was last
    /// updated at `STORED_TS`, a repeated feed is passed again at its position.
    fn update_prices_call(updates: &[Update]) -> Self {
        let mut data = vec![UPDATE_PRICES, updates.len() as u8];
        let (clock_id, clock_account) = mollusk().sysvars.keyed_account_for_clock_sysvar();
        let mut metas = vec![
            AccountMeta::new_readonly(REPORTER, true),
            AccountMeta::new_readonly(config_address(), false),
            AccountMeta::new_readonly(clock_id, false),
        ];
        let mut accounts = vec![
            (REPORTER, system_account(0)),
            (config_address(), config_account(OWNER, &[], &[REPORTER])),
            (clock_id, clock_account),
        ];
        for update in updates {
            update.encode_into(&mut data);
            let address = feed_address(update.feed_id);
            metas.push(AccountMeta::new(address, false));
            if !accounts.iter().any(|(known, _)| *known == address) {
                accounts.push((address, feed_account(update.feed_id, STORED_TS)));
            }
        }
        Self {
            data,
            metas,
            accounts,
        }
    }

    /// A valid call updating `FEED_A` once.
    fn valid_update() -> Self {
        Self::update_prices_call(&[Update::new(FEED_A, NEW_TS, NEW_PRICE)])
    }

    /// Puts `account` at the address of the Feed in position `index`.
    fn set_feed_account(&mut self, index: usize, account: Account) {
        let address = self.metas[index].pubkey;
        let (_, slot) = self
            .accounts
            .iter_mut()
            .find(|(known, _)| *known == address)
            .expect("Failed to find the Feed account in the call");
        *slot = account;
    }
}

/// Expected `PRICES_UPDATED` event.
fn expected_event(updates: &[Update]) -> Vec<u8> {
    let mut event = vec![PRICES_UPDATED, updates.len() as u8];
    for update in updates {
        update.encode_into(&mut event);
    }
    event
}

/// Asserts the Feed of `update.feed_id` holds `update`, written at the Clock
/// time and slot, with its other fields unchanged.
fn assert_feed_updated(result: &InstructionResult, update: Update) {
    let feed = resulting_account(result, &feed_address(update.feed_id));
    assert_eq!(feed.data.len(), Feed::LEN);
    let state = feed_state(&feed);
    assert_eq!(state.discriminator, discriminator::FEED);
    assert_eq!(state.feed_id, update.feed_id);
    assert_eq!(state.aggregated_ts(), update.aggregated_ts);
    assert_eq!(state.price(), update.price);
    assert_eq!(state.onchain_ts(), CLOCK_TS);
    assert_eq!(state.onchain_slot(), CLOCK_SLOT);
    assert_eq!(state.decimals, FEED_DECIMALS);
    let mut description = [0u8; DESCRIPTION_LEN];
    description[..FEED_DESCRIPTION.len()].copy_from_slice(FEED_DESCRIPTION);
    assert_eq!(state.description, description);
    assert_eq!(state.reserved, [0; 32]);
}

/// Error params of an entry with its account: `feed_id(4) | address(32)`.
fn feed_id_and_address_params(feed_id: [u8; FEED_ID_LEN], address: Address) -> Vec<u8> {
    let mut params = feed_id.to_vec();
    params.extend_from_slice(address.as_ref());
    params
}

/// Error params of a timestamp error:
/// `feed_id(4) | aggregated_ts(6) | compared_ts(6)`.
fn feed_id_and_timestamps_params(
    feed_id: [u8; FEED_ID_LEN],
    aggregated_ts: u64,
    compared_ts: u64,
) -> Vec<u8> {
    let mut params = feed_id.to_vec();
    params.extend_from_slice(&u48_bytes(aggregated_ts));
    params.extend_from_slice(&u48_bytes(compared_ts));
    params
}

#[test]
fn updates_one_feed() {
    let update = Update::new(FEED_A, NEW_TS, NEW_PRICE);
    let mollusk = mollusk();
    let result = Case::update_prices_call(&[update]).run(&mollusk);
    assert_ok(&result);
    assert_feed_updated(&result, update);
    assert_eq!(take_events(&mollusk), vec![expected_event(&[update])]);
    println!("update_prices 1 feed CU: {}", result.compute_units_consumed);
}

#[test]
fn updates_each_feed_in_batch() {
    let updates = [
        Update::new(FEED_A, NEW_TS, 100),
        Update::new(FEED_B, NEW_TS - 1, 200),
        Update::new(FEED_C, NEW_TS - 2, 300),
    ];
    let mollusk = mollusk();
    let result = Case::update_prices_call(&updates).run(&mollusk);
    assert_ok(&result);
    for update in updates {
        assert_feed_updated(&result, update);
    }
    assert_eq!(take_events(&mollusk), vec![expected_event(&updates)]);
    println!(
        "update_prices 3 feeds CU: {}",
        result.compute_units_consumed
    );
}

#[test]
fn updates_largest_batch() {
    let updates: Vec<Update> = (0..LARGEST_BATCH)
        .map(|n| Update::new(feed_id_of(n), NEW_TS, n as i128))
        .collect();
    let mollusk = mollusk();
    let result = Case::update_prices_call(&updates).run(&mollusk);
    assert_ok(&result);
    for update in &updates {
        assert_feed_updated(&result, *update);
    }
    assert_eq!(take_events(&mollusk), vec![expected_event(&updates)]);
    println!(
        "update_prices {LARGEST_BATCH} feeds CU: {}",
        result.compute_units_consumed
    );
}

#[test]
fn applies_repeated_feed_entries_in_order() {
    let updates = [
        Update::new(FEED_A, NEW_TS - 1, 100),
        Update::new(FEED_A, NEW_TS, 200),
    ];
    let mollusk = mollusk();
    let result = Case::update_prices_call(&updates).run(&mollusk);
    assert_ok(&result);
    assert_feed_updated(&result, updates[1]);
    assert_eq!(take_events(&mollusk), vec![expected_event(&updates)]);
}

#[test]
fn accepts_zero_and_negative_prices() {
    let updates = [
        Update::new(FEED_A, NEW_TS, 0),
        Update::new(FEED_B, NEW_TS, i128::MIN),
    ];
    let result = Case::update_prices_call(&updates).run(&mollusk());
    assert_ok(&result);
    for update in updates {
        assert_feed_updated(&result, update);
    }
}

#[test]
fn accepts_first_update_of_new_feed() {
    let update = Update::new(FEED_A, 1, NEW_PRICE);
    let mut case = Case::update_prices_call(&[update]);
    // A Feed as `create_feed` leaves it: timestamps, price and slot all 0.
    let mut account = feed_account(FEED_A, 0);
    let feed =
        Feed::from_bytes_mut(&mut account.data).expect("Failed to view Feed data, wrong length");
    feed.price = [0; 16];
    feed.onchain_ts = [0; TIMESTAMP_LEN];
    feed.onchain_slot = [0; 8];
    case.set_feed_account(FIRST_FEED_INDEX, account);
    let result = case.run(&mollusk());
    assert_ok(&result);
    assert_feed_updated(&result, update);
}

#[test]
fn accepts_timestamp_one_second_before_future_limit() {
    let update = Update::new(FEED_A, CLOCK_TS + 59, NEW_PRICE);
    let result = Case::update_prices_call(&[update]).run(&mollusk());
    assert_ok(&result);
    assert_feed_updated(&result, update);
}

#[test]
fn accepts_reporter_in_any_slot() {
    let mut case = Case::valid_update();
    case.accounts[CONFIG_INDEX].1 = config_account(OWNER, &[], &[Address::new_unique(), REPORTER]);
    assert_ok(&case.run(&mollusk()));
}

#[test]
fn rejects_data_shorter_than_2_bytes() {
    let mut case = Case::valid_update();
    case.data.truncate(1);
    case.expect_err(PushOracleError::InvalidInstructionDataLength);
}

#[test]
fn rejects_zero_count() {
    let case = Case::update_prices_call(&[]);
    case.expect_err(PushOracleError::InvalidUpdateCount);
}

#[test]
fn rejects_data_length_not_matching_count() {
    let mut case = Case::valid_update();
    case.data.push(0);
    case.expect_err(PushOracleError::InvalidUpdateCount);

    case = Case::valid_update();
    case.data.pop();
    case.expect_err(PushOracleError::InvalidUpdateCount);
}

#[test]
fn rejects_fewer_feed_accounts_than_entries() {
    let mut case = Case::valid_update();
    case.metas.pop();
    case.accounts.pop();
    case.expect_err(PushOracleError::InvalidAccountCount);
}

#[test]
fn rejects_more_feed_accounts_than_entries() {
    let mut case = Case::valid_update();
    let extra = feed_address(FEED_B);
    case.metas.push(AccountMeta::new(extra, false));
    case.accounts.push((extra, feed_account(FEED_B, STORED_TS)));
    case.expect_err(PushOracleError::InvalidAccountCount);
}

#[test]
fn rejects_missing_config_account() {
    let mut case = Case::valid_update();
    case.metas.truncate(1);
    case.accounts.truncate(1);
    case.expect_err(PushOracleError::InvalidAccountCount);
}

#[test]
fn rejects_reporter_that_did_not_sign() {
    let mut case = Case::valid_update();
    case.metas[REPORTER_INDEX].is_signer = false;
    case.expect_err(PushOracleError::MissingSignature);
}

#[test]
fn rejects_wrong_clock_sysvar_address() {
    let mut case = Case::valid_update();
    let clock_account = case.accounts[CLOCK_INDEX].1.clone();
    case.replace(CLOCK_INDEX, Address::new_unique(), clock_account);
    case.expect_err(PushOracleError::InvalidClockSysvar);
}

#[test]
fn rejects_config_not_owned_by_program() {
    let mut case = Case::valid_update();
    case.accounts[CONFIG_INDEX].1.owner = solana_sdk_ids::system_program::id();
    case.expect_err(PushOracleError::InvalidConfigAccount);
}

#[test]
fn rejects_config_with_wrong_data_length() {
    let mut case = Case::valid_update();
    case.accounts[CONFIG_INDEX].1.data.push(0);
    case.expect_err(PushOracleError::InvalidConfigAccount);
}

#[test]
fn rejects_config_with_wrong_discriminator() {
    let mut case = Case::valid_update();
    case.accounts[CONFIG_INDEX].1.data[0] = 1;
    case.expect_err(PushOracleError::InvalidConfigAccount);
}

#[test]
fn rejects_admin_that_is_not_reporter() {
    let admin = Address::new_unique();
    let mut case = Case::valid_update();
    case.accounts[CONFIG_INDEX].1 = config_account(OWNER, &[admin], &[REPORTER]);
    case.replace(REPORTER_INDEX, admin, system_account(0));
    case.expect_err(PushOracleError::NotReporter);
}

#[test]
fn rejects_reporter_in_slot_beyond_reporter_count() {
    let mut case = Case::valid_update();
    let config = &mut case.accounts[CONFIG_INDEX].1;
    *config = config_account(OWNER, &[], &[Address::new_unique(), REPORTER]);
    // REPORTER stays in the second slot, but only the first slot counts.
    Config::from_bytes_mut(&mut config.data)
        .expect("Failed to view Config data, wrong length")
        .reporter_count = 1;
    case.expect_err(PushOracleError::NotReporter);
}

#[test]
fn rejects_readonly_second_feed_with_its_feed_id_and_address() {
    let mut case = Case::update_prices_call(&[
        Update::new(FEED_A, NEW_TS, NEW_PRICE),
        Update::new(FEED_B, NEW_TS, NEW_PRICE),
    ]);
    case.metas[FIRST_FEED_INDEX + 1].is_writable = false;
    case.expect_err_with_log(
        PushOracleError::AccountNotWritable,
        &feed_id_and_address_params(FEED_B, feed_address(FEED_B)),
    );
}

#[test]
fn rejects_readonly_feed_before_checking_owner() {
    let mut case = Case::valid_update();
    case.metas[FIRST_FEED_INDEX].is_writable = false;
    case.set_feed_account(FIRST_FEED_INDEX, system_account(1));
    case.expect_err_with_log(
        PushOracleError::AccountNotWritable,
        &feed_id_and_address_params(FEED_A, feed_address(FEED_A)),
    );
}

#[test]
fn rejects_feed_not_yet_created() {
    // The Feed PDA holds no account yet: system owned, no data.
    let mut case = Case::valid_update();
    case.set_feed_account(FIRST_FEED_INDEX, Account::default());
    case.expect_err_with_log(
        PushOracleError::InvalidFeedOwner,
        &feed_id_and_address_params(FEED_A, feed_address(FEED_A)),
    );
}

#[test]
fn rejects_forged_feed_owned_by_another_program() {
    // Same layout and feed ID as a real Feed, at an address another program owns.
    let forged = Address::new_unique();
    let mut account = feed_account(FEED_A, STORED_TS);
    account.owner = Address::new_unique();
    let mut case = Case::valid_update();
    case.replace(FIRST_FEED_INDEX, forged, account);
    case.expect_err_with_log(
        PushOracleError::InvalidFeedOwner,
        &feed_id_and_address_params(FEED_A, forged),
    );
}

#[test]
fn rejects_reporter_passed_as_feed() {
    let mut case = Case::valid_update();
    case.metas[FIRST_FEED_INDEX].pubkey = REPORTER;
    // FEED_A's account is no longer referenced.
    case.accounts.truncate(FIRST_FEED_INDEX);
    case.expect_err_with_log(
        PushOracleError::InvalidFeedOwner,
        &feed_id_and_address_params(FEED_A, REPORTER),
    );
}

#[test]
fn rejects_config_passed_as_feed() {
    let mut case = Case::valid_update();
    case.metas[FIRST_FEED_INDEX].pubkey = config_address();
    // FEED_A's account is no longer referenced.
    case.accounts.truncate(FIRST_FEED_INDEX);
    case.expect_err_with_log(
        PushOracleError::InvalidFeedDataLength,
        &feed_id_and_address_params(FEED_A, config_address()),
    );
}

#[test]
fn rejects_feed_with_wrong_data_length() {
    let mut case = Case::valid_update();
    let mut account = feed_account(FEED_A, STORED_TS);
    account.data.push(0);
    case.set_feed_account(FIRST_FEED_INDEX, account);
    case.expect_err_with_log(
        PushOracleError::InvalidFeedDataLength,
        &feed_id_and_address_params(FEED_A, feed_address(FEED_A)),
    );
}

#[test]
fn rejects_closed_feed() {
    let mut case = Case::valid_update();
    case.set_feed_account(FIRST_FEED_INDEX, closed_feed_account());
    case.expect_err_with_log(
        PushOracleError::FeedClosed,
        &feed_id_and_address_params(FEED_A, feed_address(FEED_A)),
    );
}

#[test]
fn rejects_0_byte_account_someone_else_created_for_program() {
    // No data to read: the length check must reject it first.
    let forged = Address::new_unique();
    let mut account = closed_feed_account();
    account.data = Vec::new();
    let mut case = Case::valid_update();
    case.replace(FIRST_FEED_INDEX, forged, account);
    case.expect_err_with_log(
        PushOracleError::InvalidFeedDataLength,
        &feed_id_and_address_params(FEED_A, forged),
    );
}

#[test]
fn rejects_90_byte_zeroed_account_someone_else_created_for_program() {
    // A zeroed account owned by this program, at a non-PDA address. Its feed
    // ID is 0, so it would pass the feed ID check for an entry of feed 0.
    let feed_id = [0; FEED_ID_LEN];
    let forged = Address::new_unique();
    let mut account = feed_account(feed_id, STORED_TS);
    account.data = vec![0; account.data.len()];
    let mut case = Case::update_prices_call(&[Update::new(feed_id, NEW_TS, NEW_PRICE)]);
    case.replace(FIRST_FEED_INDEX, forged, account);
    case.expect_err_with_log(
        PushOracleError::InvalidFeedDiscriminator,
        &feed_id_and_address_params(feed_id, forged),
    );
}

#[test]
fn rejects_zeroed_account_before_checking_feed_id() {
    // The zeroed account fails both the discriminator and the feed ID check.
    let forged = Address::new_unique();
    let mut account = feed_account(FEED_A, STORED_TS);
    account.data = vec![0; account.data.len()];
    let mut case = Case::valid_update();
    case.replace(FIRST_FEED_INDEX, forged, account);
    case.expect_err_with_log(
        PushOracleError::InvalidFeedDiscriminator,
        &feed_id_and_address_params(FEED_A, forged),
    );
}

#[test]
fn rejects_1_byte_zeroed_account_someone_else_created_for_program() {
    // Same owner and length as a closed record, but not its discriminator.
    let forged = Address::new_unique();
    let mut account = closed_feed_account();
    account.data = vec![0];
    let mut case = Case::valid_update();
    case.replace(FIRST_FEED_INDEX, forged, account);
    case.expect_err_with_log(
        PushOracleError::InvalidFeedDiscriminator,
        &feed_id_and_address_params(FEED_A, forged),
    );
}

#[test]
fn rejects_closed_feed_of_another_feed_id_with_its_address() {
    // The closed record of FEED_B is passed for an entry of FEED_A.
    let mut case = Case::valid_update();
    case.replace(
        FIRST_FEED_INDEX,
        feed_address(FEED_B),
        closed_feed_account(),
    );
    case.expect_err_with_log(
        PushOracleError::FeedClosed,
        &feed_id_and_address_params(FEED_A, feed_address(FEED_B)),
    );
}

#[test]
fn rejects_feed_of_another_feed_id_with_its_address() {
    // The Feed of FEED_B is passed for an entry of FEED_A.
    let mut case = Case::valid_update();
    case.replace(
        FIRST_FEED_INDEX,
        feed_address(FEED_B),
        feed_account(FEED_B, STORED_TS),
    );
    case.expect_err_with_log(
        PushOracleError::FeedIdMismatch,
        &feed_id_and_address_params(FEED_A, feed_address(FEED_B)),
    );
}

#[test]
fn rejects_feed_id_mismatch_before_checking_timestamps() {
    // The Feed of FEED_B is passed for an entry of FEED_A, and the entry is
    // also stale against it.
    let mut case = Case::update_prices_call(&[Update::new(FEED_A, STORED_TS, NEW_PRICE)]);
    case.replace(
        FIRST_FEED_INDEX,
        feed_address(FEED_B),
        feed_account(FEED_B, STORED_TS),
    );
    case.expect_err_with_log(
        PushOracleError::FeedIdMismatch,
        &feed_id_and_address_params(FEED_A, feed_address(FEED_B)),
    );
}

#[test]
fn rejects_timestamp_equal_to_stored() {
    let case = Case::update_prices_call(&[Update::new(FEED_A, STORED_TS, NEW_PRICE)]);
    case.expect_err_with_log(
        PushOracleError::StaleTimestamp,
        &feed_id_and_timestamps_params(FEED_A, STORED_TS, STORED_TS),
    );
}

#[test]
fn rejects_timestamp_older_than_stored() {
    let case = Case::update_prices_call(&[Update::new(FEED_A, STORED_TS - 1, NEW_PRICE)]);
    case.expect_err_with_log(
        PushOracleError::StaleTimestamp,
        &feed_id_and_timestamps_params(FEED_A, STORED_TS - 1, STORED_TS),
    );
}

#[test]
fn rejects_stale_timestamp_decided_by_highest_byte() {
    // 2^40 - 1 is larger than 2^40 in the low 5 bytes, smaller in the highest
    // one. Comparing only the low 4 bytes would accept the entry.
    let stored_ts = 1 << 40;
    let mut case = Case::update_prices_call(&[Update::new(FEED_A, stored_ts - 1, NEW_PRICE)]);
    case.set_feed_account(FIRST_FEED_INDEX, feed_account(FEED_A, stored_ts));
    case.expect_err_with_log(
        PushOracleError::StaleTimestamp,
        &feed_id_and_timestamps_params(FEED_A, stored_ts - 1, stored_ts),
    );
}

#[test]
fn accepts_timestamps_regardless_of_adjacent_bytes() {
    // The bytes around both timestamps are all ones (feed ID before, price
    // after). Read as part of a timestamp, they would make it huge: the entry
    // past the future limit, or the stored one newer than the entry.
    let feed_id = [0xFF; FEED_ID_LEN];
    let update = Update::new(feed_id, STORED_TS + 1, -1);
    let mut case = Case::update_prices_call(&[update]);
    let mut account = feed_account(feed_id, STORED_TS);
    Feed::from_bytes_mut(&mut account.data)
        .expect("Failed to view Feed data, wrong length")
        .price = (-1i128).to_le_bytes();
    case.set_feed_account(FIRST_FEED_INDEX, account);
    let result = case.run(&mollusk());
    assert_ok(&result);
    assert_feed_updated(&result, update);
}

#[test]
fn rejects_repeated_feed_entry_not_after_previous_entry() {
    let case = Case::update_prices_call(&[
        Update::new(FEED_A, NEW_TS, 100),
        Update::new(FEED_A, NEW_TS, 200),
    ]);
    // The stored timestamp is the one the first entry wrote.
    case.expect_err_with_log(
        PushOracleError::StaleTimestamp,
        &feed_id_and_timestamps_params(FEED_A, NEW_TS, NEW_TS),
    );
}

#[test]
fn rejects_timestamp_at_future_limit() {
    let case = Case::update_prices_call(&[Update::new(FEED_A, CLOCK_TS + 60, NEW_PRICE)]);
    case.expect_err_with_log(
        PushOracleError::TimestampTooFarInFuture,
        &feed_id_and_timestamps_params(FEED_A, CLOCK_TS + 60, CLOCK_TS),
    );
}

#[test]
fn rejects_stale_timestamp_before_checking_future_limit() {
    // The entry is also past the future limit.
    let mut case = Case::update_prices_call(&[Update::new(FEED_A, CLOCK_TS + 90, NEW_PRICE)]);
    case.set_feed_account(FIRST_FEED_INDEX, feed_account(FEED_A, CLOCK_TS + 100));
    case.expect_err_with_log(
        PushOracleError::StaleTimestamp,
        &feed_id_and_timestamps_params(FEED_A, CLOCK_TS + 90, CLOCK_TS + 100),
    );
}
