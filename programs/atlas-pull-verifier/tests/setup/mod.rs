//! Shared test helpers for the Mollusk tests.
// Each test file compiles this module separately and uses only part of it.
#![allow(dead_code)]

use {
    atlas_pull_verifier_interface::{
        discriminator,
        error::PullVerifierError,
        seeds,
        state::{Config, Pod, SignerEntry},
        EVM_ADDRESS_LEN, INITIAL_THRESHOLD, MAX_SIGNERS,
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
/// Balance of every account built in tests: 1 SOL, far above the rent-exempt
/// minimum of any of them, so rent never fails a test.
pub const RENT_EXEMPT_LAMPORTS: u64 = 1_000_000_000;

/// Clock time in tests, in seconds.
pub const CLOCK_TS: i64 = 1_800_000_000;

/// Config Owner in the tests of Owner-only instructions.
pub const OWNER: Address = Address::new_from_array([0x11; 32]);

/// A signer address and its `active_at`.
pub type SignerWithActiveAt = ([u8; EVM_ADDRESS_LEN], i64);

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

    /// Asserts the call fails with `error` and logs no `Program data:` entry.
    pub fn expect_err(&self, error: PullVerifierError) {
        let mollusk = mollusk();
        mollusk.process_and_validate_instruction(
            &self.instruction(),
            &self.accounts,
            &[Check::err(ProgramError::Custom(error.code()))],
        );
        assert!(take_events(&mollusk).is_empty());
    }
}

/// Creates a Mollusk instance with the program loaded, logs captured and the
/// Clock at `CLOCK_TS`.
/// The `.so` is found via `SBF_OUT_DIR`, set in `.cargo/config.toml`.
pub fn mollusk() -> Mollusk {
    let mut mollusk = Mollusk::new(&PROGRAM_ID, "atlas_pull_verifier");
    mollusk.logger = Some(LogCollector::new_ref());
    mollusk.sysvars.clock.unix_timestamp = CLOCK_TS;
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

/// Initialized Config account with the given signers.
pub fn config_account(owner: Address, signers: &[SignerWithActiveAt]) -> Account {
    assert!(signers.len() <= MAX_SIGNERS, "Too many signers for Config");
    let mut data = vec![0; Config::LEN];
    let config =
        Config::from_bytes_mut(&mut data).expect("Failed to view Config data, wrong length");
    config.discriminator = discriminator::CONFIG;
    config.threshold = INITIAL_THRESHOLD;
    config.signer_count = signers.len() as u8;
    for (slot, &(signer, active_at)) in config.signers.iter_mut().zip(signers) {
        *slot = SignerEntry {
            signer,
            active_at: active_at.to_le_bytes(),
        };
    }
    config.owner = owner.to_bytes();
    Account {
        lamports: RENT_EXEMPT_LAMPORTS,
        data,
        owner: PROGRAM_ID,
        executable: false,
        rent_epoch: 0,
    }
}

/// `count` distinct signers that are already active.
pub fn active_signers(count: usize) -> Vec<SignerWithActiveAt> {
    (1..=count)
        .map(|n| ([n as u8; EVM_ADDRESS_LEN], CLOCK_TS - 1))
        .collect()
}

/// Asserts Config has exactly `expected` signers, in order, and is otherwise
/// unchanged.
pub fn assert_signers(result: &InstructionResult, expected: &[SignerWithActiveAt]) {
    let config = resulting_account(result, &config_address());
    assert_eq!(config.data, config_account(OWNER, expected).data);
}

/// Views the data of a Config account.
pub fn config_state(account: &Account) -> &Config {
    Config::from_bytes(&account.data).expect("Failed to view Config data, wrong length")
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
