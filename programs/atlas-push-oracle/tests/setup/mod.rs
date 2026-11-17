//! Shared test helpers for the Mollusk and LiteSVM tests.
// Each test file compiles this module separately and uses only part of it.
#![allow(dead_code)]

use {
    atlas_push_oracle_interface::{
        discriminator,
        error::PushOracleError,
        event, seeds,
        state::{Config, Feed, Pod},
        FEED_ID_LEN, MAX_ADMINS, MAX_REPORTERS, TIMESTAMP_LEN,
    },
    base64::{engine::general_purpose::STANDARD, Engine},
    mollusk_svm::{
        result::{Check, InstructionResult},
        Mollusk,
    },
    solana_account::Account,
    solana_address::Address,
    solana_instruction::{AccountMeta, Instruction},
    solana_program_error::ProgramError,
    solana_svm_log_collector::LogCollector,
};

/// Arbitrary program ID used in tests.
pub const PROGRAM_ID: Address = Address::new_from_array([0xA7; 32]);
/// Clock time in tests, in seconds.
pub const CLOCK_TS: u64 = 1_800_000_000;
/// Clock slot in tests.
pub const CLOCK_SLOT: u64 = 400_000_000;
/// Decimals of the Feed built by `feed_account`.
pub const FEED_DECIMALS: u8 = 18;
/// Description of the Feed built by `feed_account`.
pub const FEED_DESCRIPTION: &[u8] = b"BTC/USD";
/// Price held by the Feed built by `feed_account`.
pub const FEED_PRICE: i128 = 1;
/// Balance of every account built in tests: 1 SOL, far above the rent-exempt
/// minimum of any of them, so rent never fails a test.
pub const RENT_EXEMPT_LAMPORTS: u64 = 1_000_000_000;

/// One instruction call: data, account metas and account states.
/// Each test file builds its valid call in `impl Case`.
pub struct Case {
    pub data: Vec<u8>,
    pub metas: Vec<AccountMeta>,
    pub accounts: Vec<(Address, Account)>,
}

impl Case {
    /// Puts `account` at `address` in position `index`, keeping its signer
    /// and writable flags.
    pub fn replace(&mut self, index: usize, address: Address, account: Account) {
        self.metas[index].pubkey = address;
        self.accounts[index] = (address, account);
    }

    pub fn instruction(&self) -> Instruction {
        Instruction::new_with_bytes(PROGRAM_ID, &self.data, self.metas.clone())
    }

    pub fn run(&self, mollusk: &Mollusk) -> InstructionResult {
        mollusk.process_instruction(&self.instruction(), &self.accounts)
    }

    /// Asserts the call fails with `error` and logs no `Program data:` entry,
    /// neither an event nor an error log.
    pub fn expect_err(&self, error: PushOracleError) {
        let mollusk = mollusk();
        mollusk.process_and_validate_instruction(
            &self.instruction(),
            &self.accounts,
            &[Check::err(ProgramError::Custom(error.code()))],
        );
        assert!(take_events(&mollusk).is_empty());
    }

    /// Asserts the call fails with `error` and writes only the error log
    /// `ERROR | code(4 LE) | params`.
    pub fn expect_err_with_log(&self, error: PushOracleError, params: &[u8]) {
        let mollusk = mollusk();
        mollusk.process_and_validate_instruction(
            &self.instruction(),
            &self.accounts,
            &[Check::err(ProgramError::Custom(error.code()))],
        );
        let mut expected_error_log = vec![event::ERROR];
        expected_error_log.extend_from_slice(&error.code().to_le_bytes());
        expected_error_log.extend_from_slice(params);
        assert_eq!(take_events(&mollusk), vec![expected_error_log]);
    }
}

/// Creates a Mollusk instance with the program loaded, logs captured and the
/// Clock at `CLOCK_TS` and `CLOCK_SLOT`.
/// The `.so` is found via `SBF_OUT_DIR`, set in `.cargo/config.toml`.
pub fn mollusk() -> Mollusk {
    let mut mollusk = Mollusk::new(&PROGRAM_ID, "atlas_push_oracle");
    mollusk.logger = Some(LogCollector::new_ref());
    mollusk.sysvars.clock.unix_timestamp = CLOCK_TS as i64;
    mollusk.sysvars.clock.slot = CLOCK_SLOT;
    mollusk
}

/// Decoded `Program data:` entries emitted by the last instruction.
pub fn take_events(mollusk: &Mollusk) -> Vec<Vec<u8>> {
    let logger = mollusk
        .logger
        .as_ref()
        .expect("Failed to get the log collector, Mollusk logger is not set");
    let events = decode_program_data(logger.borrow().get_recorded_content());
    *logger.borrow_mut() = LogCollector::default();
    events
}

/// Decoded payloads of the `Program data:` lines in `logs`.
pub fn decode_program_data(logs: &[String]) -> Vec<Vec<u8>> {
    logs.iter()
        .filter_map(|line| line.strip_prefix("Program data: "))
        .map(|b64| {
            STANDARD
                .decode(b64)
                .expect("Failed to decode event data as base64")
        })
        .collect()
}

/// System-owned account with no data and the given lamports.
pub fn system_account(lamports: u64) -> Account {
    Account::new(lamports, 0, &solana_sdk_ids::system_program::id())
}

/// Asserts the instruction succeeded.
pub fn assert_ok(result: &InstructionResult) {
    assert!(result.program_result.is_ok(), "{:?}", result.program_result);
}

/// Returns the post-execution state of the account at `address`.
pub fn resulting_account(result: &InstructionResult, address: &Address) -> Account {
    result
        .get_account(address)
        .expect("Failed to find the account in the instruction result")
        .clone()
}

/// ProgramData address of `PROGRAM_ID`.
pub fn program_data_address() -> Address {
    Address::find_program_address(
        &[PROGRAM_ID.as_ref()],
        &solana_sdk_ids::bpf_loader_upgradeable::id(),
    )
    .0
}

/// Canonical Config PDA.
pub fn config_address() -> Address {
    Address::find_program_address(&[seeds::CONFIG], &PROGRAM_ID).0
}

/// Initialized Config account with the given roles.
pub fn config_account(owner: Address, admins: &[Address], reporters: &[Address]) -> Account {
    assert!(admins.len() <= MAX_ADMINS, "Too many admins for Config");
    assert!(
        reporters.len() <= MAX_REPORTERS,
        "Too many reporters for Config"
    );
    let mut data = vec![0; Config::LEN];
    let config =
        Config::from_bytes_mut(&mut data).expect("Failed to view Config data, wrong length");
    config.discriminator = discriminator::CONFIG;
    config.owner = owner.to_bytes();
    config.admin_count = admins.len() as u8;
    for (slot, admin) in config.admins.iter_mut().zip(admins) {
        *slot = admin.to_bytes();
    }
    config.reporter_count = reporters.len() as u8;
    for (slot, reporter) in config.reporters.iter_mut().zip(reporters) {
        *slot = reporter.to_bytes();
    }
    Account {
        lamports: RENT_EXEMPT_LAMPORTS,
        data,
        owner: PROGRAM_ID,
        executable: false,
        rent_epoch: 0,
    }
}

/// Views the data of a Config account.
pub fn config_state(account: &Account) -> &Config {
    Config::from_bytes(&account.data).expect("Failed to view Config data, wrong length")
}

/// Canonical Feed PDA of `feed_id`.
pub fn feed_address(feed_id: [u8; FEED_ID_LEN]) -> Address {
    Address::find_program_address(&[&feed_id], &PROGRAM_ID).0
}

/// Views the data of a Feed account.
pub fn feed_state(account: &Account) -> &Feed {
    Feed::from_bytes(&account.data).expect("Failed to view Feed data, wrong length")
}

/// `value` as u48 little-endian bytes.
pub fn u48_bytes(value: u64) -> [u8; TIMESTAMP_LEN] {
    let [b0, b1, b2, b3, b4, b5, _, _] = value.to_le_bytes();
    [b0, b1, b2, b3, b4, b5]
}

/// Active Feed of `feed_id` holding `FEED_PRICE` aggregated at `aggregated_ts`.
pub fn feed_account(feed_id: [u8; FEED_ID_LEN], aggregated_ts: u64) -> Account {
    let mut data = vec![0; Feed::LEN];
    let feed = Feed::from_bytes_mut(&mut data).expect("Failed to view Feed data, wrong length");
    feed.discriminator = discriminator::FEED;
    feed.feed_id = feed_id;
    feed.aggregated_ts = u48_bytes(aggregated_ts);
    feed.price = FEED_PRICE.to_le_bytes();
    feed.decimals = FEED_DECIMALS;
    feed.onchain_ts = u48_bytes(aggregated_ts);
    feed.onchain_slot = 1u64.to_le_bytes();
    feed.description[..FEED_DESCRIPTION.len()].copy_from_slice(FEED_DESCRIPTION);
    Account {
        lamports: RENT_EXEMPT_LAMPORTS,
        data,
        owner: PROGRAM_ID,
        executable: false,
        rent_epoch: 0,
    }
}

/// Closed Feed account: the discriminator byte only.
pub fn closed_feed_account() -> Account {
    Account {
        lamports: RENT_EXEMPT_LAMPORTS,
        data: vec![discriminator::CLOSED_FEED],
        owner: PROGRAM_ID,
        executable: false,
        rent_epoch: 0,
    }
}

/// PDA of `seeds` derived with the first valid bump below the canonical one.
pub fn non_canonical_pda(seeds: &[&[u8]], program_id: &Address) -> Address {
    let (_, canonical_bump) = Address::find_program_address(seeds, program_id);
    (0..canonical_bump)
        .rev()
        .find_map(|bump| {
            let bump = [bump];
            let mut seeds_with_bump = seeds.to_vec();
            seeds_with_bump.push(&bump);
            Address::create_program_address(&seeds_with_bump, program_id).ok()
        })
        .expect("Failed to find a non-canonical bump")
}
