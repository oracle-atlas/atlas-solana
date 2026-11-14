//! `initialize` instruction tests (Mollusk).

mod setup;

use {
    atlas_push_oracle_interface::{
        discriminator,
        error::PushOracleError,
        event,
        instruction::INITIALIZE,
        seeds,
        state::{Config, Pod},
    },
    mollusk_svm::{
        program::{create_program_account_loader_v3, keyed_account_for_system_program},
        result::{Check, InstructionResult},
        Mollusk,
    },
    setup::*,
    solana_account::Account,
    solana_address::Address,
    solana_instruction::{AccountMeta, Instruction},
    solana_loader_v3_interface::state::UpgradeableLoaderState,
    solana_program_error::ProgramError,
};

const AUTHORITY: Address = Address::new_from_array([0x11; 32]);

// Account positions in `initialize`.
const AUTHORITY_INDEX: usize = 0;
const CONFIG_INDEX: usize = 1;
const PROGRAM_INDEX: usize = 2;
const PROGRAM_DATA_INDEX: usize = 3;
const SYSTEM_PROGRAM_INDEX: usize = 4;

struct Case {
    data: Vec<u8>,
    metas: Vec<AccountMeta>,
    accounts: Vec<(Address, Account)>,
}

impl Case {
    /// A valid `initialize` call.
    fn valid() -> Self {
        let (system_program_id, system_program_account) = keyed_account_for_system_program();
        Self {
            data: vec![INITIALIZE],
            metas: vec![
                AccountMeta::new(AUTHORITY, true),
                AccountMeta::new(config_address(), false),
                AccountMeta::new_readonly(PROGRAM_ID, false),
                AccountMeta::new_readonly(program_data_address(), false),
                AccountMeta::new_readonly(system_program_id, false),
            ],
            accounts: vec![
                (AUTHORITY, system_account(10_000_000_000)),
                (config_address(), Account::default()),
                (PROGRAM_ID, create_program_account_loader_v3(&PROGRAM_ID)),
                (
                    program_data_address(),
                    program_data_account(Some(AUTHORITY)),
                ),
                (system_program_id, system_program_account),
            ],
        }
    }

    /// Puts `account` at `address` in position `index`, keeping its signer
    /// and writable flags.
    fn replace(&mut self, index: usize, address: Address, account: Account) {
        self.metas[index].pubkey = address;
        self.accounts[index] = (address, account);
    }

    fn instruction(&self) -> Instruction {
        Instruction::new_with_bytes(PROGRAM_ID, &self.data, self.metas.clone())
    }

    fn run(&self, mollusk: &Mollusk) -> InstructionResult {
        mollusk.process_instruction(&self.instruction(), &self.accounts)
    }

    /// Asserts the call fails with `error` and emits no event.
    fn expect_err(&self, error: PushOracleError) {
        let mollusk = mollusk();
        mollusk.process_and_validate_instruction(
            &self.instruction(),
            &self.accounts,
            &[Check::err(ProgramError::Custom(error.code()))],
        );
        assert!(take_events(&mollusk).is_empty());
    }
}

fn assert_initialized(result: &InstructionResult) {
    let config = resulting_account(result, &config_address());
    assert_eq!(config.owner, PROGRAM_ID);
    assert_eq!(config.data.len(), Config::LEN);
    let state = Config::from_bytes(&config.data).expect("Failed to view Config data, wrong length");
    assert_eq!(state.discriminator, discriminator::CONFIG);
    assert_eq!(state.owner, AUTHORITY.to_bytes());
    assert_eq!(state.reporter_count, 0);
    assert_eq!(state.admin_count, 0);
    assert!(state.reporters.iter().all(|r| r == &[0; 32]));
    assert!(state.admins.iter().all(|a| a == &[0; 32]));
}

#[test]
fn initializes_config() {
    let mollusk = mollusk();
    let result = Case::valid().run(&mollusk);
    assert!(result.program_result.is_ok(), "{:?}", result.program_result);
    assert_initialized(&result);

    let rent = mollusk.sysvars.rent.minimum_balance(Config::LEN);
    assert_eq!(resulting_account(&result, &config_address()).lamports, rent);

    let mut expected_event = vec![event::INITIALIZED];
    expected_event.extend_from_slice(AUTHORITY.as_ref());
    assert_eq!(take_events(&mollusk), vec![expected_event]);
    println!("initialize CU: {}", result.compute_units_consumed);
}

#[test]
fn initializes_prefunded_config_below_rent() {
    let mut case = Case::valid();
    case.accounts[CONFIG_INDEX].1 = system_account(1_000);
    let mollusk = mollusk();
    let result = case.run(&mollusk);
    assert!(result.program_result.is_ok(), "{:?}", result.program_result);
    assert_initialized(&result);
    let rent = mollusk.sysvars.rent.minimum_balance(Config::LEN);
    assert_eq!(resulting_account(&result, &config_address()).lamports, rent);
}

#[test]
fn initializes_prefunded_config_above_rent() {
    let mollusk = mollusk();
    let rent = mollusk.sysvars.rent.minimum_balance(Config::LEN);
    let mut case = Case::valid();
    case.accounts[CONFIG_INDEX].1 = system_account(rent + 12_345);
    let result = case.run(&mollusk);
    assert!(result.program_result.is_ok(), "{:?}", result.program_result);
    assert_initialized(&result);
    // Excess balance is kept, nothing more is charged.
    assert_eq!(
        resulting_account(&result, &config_address()).lamports,
        rent + 12_345
    );
    assert_eq!(
        resulting_account(&result, &AUTHORITY).lamports,
        10_000_000_000
    );
}

#[test]
fn rejects_wrong_data_length() {
    let mut case = Case::valid();
    case.data.push(0);
    case.expect_err(PushOracleError::InvalidInstructionDataLength);
}

#[test]
fn rejects_missing_account() {
    let mut case = Case::valid();
    case.metas.pop();
    case.accounts.pop();
    case.expect_err(PushOracleError::InvalidAccountCount);
}

#[test]
fn rejects_extra_account() {
    let mut case = Case::valid();
    let extra = Address::new_unique();
    case.metas.push(AccountMeta::new_readonly(extra, false));
    case.accounts.push((extra, system_account(1)));
    case.expect_err(PushOracleError::InvalidAccountCount);
}

#[test]
fn rejects_missing_signature() {
    let mut case = Case::valid();
    case.metas[AUTHORITY_INDEX].is_signer = false;
    case.expect_err(PushOracleError::MissingSignature);
}

#[test]
fn rejects_readonly_authority() {
    let mut case = Case::valid();
    case.metas[AUTHORITY_INDEX].is_writable = false;
    case.expect_err(PushOracleError::AccountNotWritable);
}

#[test]
fn rejects_readonly_config() {
    let mut case = Case::valid();
    case.metas[CONFIG_INDEX].is_writable = false;
    case.expect_err(PushOracleError::AccountNotWritable);
}

#[test]
fn rejects_wrong_system_program() {
    let mut case = Case::valid();
    case.replace(
        SYSTEM_PROGRAM_INDEX,
        Address::new_unique(),
        system_account(1),
    );
    case.expect_err(PushOracleError::InvalidSystemProgram);
}

#[test]
fn rejects_wrong_program_account() {
    let mut case = Case::valid();
    case.replace(
        PROGRAM_INDEX,
        Address::new_unique(),
        create_program_account_loader_v3(&PROGRAM_ID),
    );
    case.expect_err(PushOracleError::InvalidProgramAccount);
}

#[test]
fn rejects_truncated_program_account() {
    let mut case = Case::valid();
    case.accounts[PROGRAM_INDEX]
        .1
        .data
        .truncate(UpgradeableLoaderState::size_of_program() - 1);
    case.expect_err(PushOracleError::InvalidProgramDataAddress);
}

#[test]
fn rejects_program_data_at_wrong_address() {
    let mut case = Case::valid();
    case.replace(
        PROGRAM_DATA_INDEX,
        Address::new_unique(),
        program_data_account(Some(AUTHORITY)),
    );
    case.expect_err(PushOracleError::InvalidProgramDataAddress);
}

#[test]
fn rejects_former_authority_of_non_upgradeable_program() {
    // The removed authority's bytes remain in ProgramData, so this fails only
    // because of the Option tag check.
    let mut case = Case::valid();
    case.accounts[PROGRAM_DATA_INDEX].1 = program_data_account_with_removed_authority(AUTHORITY);
    case.expect_err(PushOracleError::ProgramNotUpgradeable);
}

#[test]
fn rejects_signer_that_is_not_upgrade_authority() {
    let mut case = Case::valid();
    case.accounts[PROGRAM_DATA_INDEX].1 = program_data_account(Some(Address::new_unique()));
    case.expect_err(PushOracleError::NotUpgradeAuthority);
}

#[test]
fn rejects_non_canonical_config_address() {
    let mut case = Case::valid();
    case.replace(
        CONFIG_INDEX,
        non_canonical_pda(&[seeds::CONFIG], &PROGRAM_ID),
        Account::default(),
    );
    case.expect_err(PushOracleError::InvalidConfigAddress);
}

#[test]
fn rejects_second_initialization() {
    let mollusk = mollusk();
    let first = Case::valid().run(&mollusk);
    assert!(first.program_result.is_ok(), "{:?}", first.program_result);

    let mut case = Case::valid();
    case.accounts[CONFIG_INDEX].1 = resulting_account(&first, &config_address());
    case.expect_err(PushOracleError::AlreadyInitialized);
}
