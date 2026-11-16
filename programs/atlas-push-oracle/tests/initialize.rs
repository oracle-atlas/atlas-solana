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
        ZERO_ADDRESS,
    },
    mollusk_svm::{
        program::{create_program_account_loader_v3, keyed_account_for_system_program},
        result::InstructionResult,
    },
    setup::*,
    solana_account::Account,
    solana_address::Address,
    solana_instruction::AccountMeta,
    solana_loader_v3_interface::state::UpgradeableLoaderState,
};

const AUTHORITY: Address = Address::new_from_array([0x11; 32]);
/// Starting balance of the authority, enough to pay the Config rent.
const AUTHORITY_LAMPORTS: u64 = 10_000_000_000;

// Account positions in `initialize`.
const AUTHORITY_INDEX: usize = 0;
const CONFIG_INDEX: usize = 1;
const PROGRAM_INDEX: usize = 2;
const PROGRAM_DATA_INDEX: usize = 3;
const SYSTEM_PROGRAM_INDEX: usize = 4;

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
                (AUTHORITY, system_account(AUTHORITY_LAMPORTS)),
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
}

/// Length of the placeholder program bytes after the ProgramData header.
const PROGRAM_BYTES_LEN: usize = 64;

/// ProgramData address of `PROGRAM_ID`.
fn program_data_address() -> Address {
    Address::find_program_address(
        &[PROGRAM_ID.as_ref()],
        &solana_sdk_ids::bpf_loader_upgradeable::id(),
    )
    .0
}

/// Loader v3 ProgramData account with the given upgrade authority.
fn program_data_account(upgrade_authority: Option<Address>) -> Account {
    let mut data =
        vec![0; UpgradeableLoaderState::size_of_programdata_metadata() + PROGRAM_BYTES_LEN];
    write_program_data_state(&mut data, upgrade_authority);
    Account {
        lamports: RENT_EXEMPT_LAMPORTS,
        data,
        owner: solana_sdk_ids::bpf_loader_upgradeable::id(),
        executable: false,
        rent_epoch: 0,
    }
}

/// Loader v3 ProgramData account whose authority `previous` was removed.
/// Like the loader, `None` is written over the old state, so `previous`
/// stays in the authority bytes.
fn program_data_account_with_removed_authority(previous: Address) -> Account {
    let mut account = program_data_account(Some(previous));
    write_program_data_state(&mut account.data, None);
    account
}

/// Serializes the ProgramData state into the header of `data`.
fn write_program_data_state(data: &mut [u8], upgrade_authority: Option<Address>) {
    let state = UpgradeableLoaderState::ProgramData {
        slot: 0,
        upgrade_authority_address: upgrade_authority,
    };
    bincode::serialize_into(data, &state).expect("Failed to serialize the ProgramData state");
}

fn assert_initialized(result: &InstructionResult) {
    let config = resulting_account(result, &config_address());
    assert_eq!(config.owner, PROGRAM_ID);
    assert_eq!(config.data.len(), Config::LEN);
    let state = config_state(&config);
    assert_eq!(state.discriminator, discriminator::CONFIG);
    assert_eq!(state.owner, AUTHORITY.to_bytes());
    assert_eq!(state.reporter_count, 0);
    assert_eq!(state.admin_count, 0);
    assert!(state.reporters.iter().all(|r| r == &ZERO_ADDRESS));
    assert!(state.admins.iter().all(|a| a == &ZERO_ADDRESS));
}

#[test]
fn creates_config_owned_by_upgrade_authority() {
    let mollusk = mollusk();
    let result = Case::valid().run(&mollusk);
    assert_ok(&result);
    assert_initialized(&result);

    let rent = mollusk.sysvars.rent.minimum_balance(Config::LEN);
    assert_eq!(resulting_account(&result, &config_address()).lamports, rent);
    // The authority pays the full rent.
    assert_eq!(
        resulting_account(&result, &AUTHORITY).lamports,
        AUTHORITY_LAMPORTS - rent
    );

    let mut expected_event = vec![event::INITIALIZED];
    expected_event.extend_from_slice(AUTHORITY.as_ref());
    assert_eq!(take_events(&mollusk), vec![expected_event]);
    println!("initialize CU: {}", result.compute_units_consumed);
}

#[test]
fn tops_up_prefunded_config_to_rent_exemption() {
    let mut case = Case::valid();
    case.accounts[CONFIG_INDEX].1 = system_account(1_000);
    let mollusk = mollusk();
    let result = case.run(&mollusk);
    assert_ok(&result);
    assert_initialized(&result);
    let rent = mollusk.sysvars.rent.minimum_balance(Config::LEN);
    assert_eq!(resulting_account(&result, &config_address()).lamports, rent);
    // The authority pays only the shortfall.
    assert_eq!(
        resulting_account(&result, &AUTHORITY).lamports,
        AUTHORITY_LAMPORTS - (rent - 1_000)
    );
}

#[test]
fn keeps_excess_balance_of_prefunded_config() {
    let mollusk = mollusk();
    let rent = mollusk.sysvars.rent.minimum_balance(Config::LEN);
    let mut case = Case::valid();
    case.accounts[CONFIG_INDEX].1 = system_account(rent + 12_345);
    let result = case.run(&mollusk);
    assert_ok(&result);
    assert_initialized(&result);
    // Excess balance is kept, nothing more is charged.
    assert_eq!(
        resulting_account(&result, &config_address()).lamports,
        rent + 12_345
    );
    assert_eq!(
        resulting_account(&result, &AUTHORITY).lamports,
        AUTHORITY_LAMPORTS
    );
}

#[test]
fn rejects_data_not_1_byte() {
    let mut case = Case::valid();
    case.data.push(0);
    case.expect_err(PushOracleError::InvalidInstructionDataLength);
}

#[test]
fn rejects_fewer_than_five_accounts() {
    let mut case = Case::valid();
    case.metas.pop();
    case.accounts.pop();
    case.expect_err(PushOracleError::InvalidAccountCount);
}

#[test]
fn rejects_more_than_five_accounts() {
    let mut case = Case::valid();
    let extra = Address::new_unique();
    case.metas.push(AccountMeta::new_readonly(extra, false));
    case.accounts.push((extra, system_account(1)));
    case.expect_err(PushOracleError::InvalidAccountCount);
}

#[test]
fn rejects_authority_that_did_not_sign() {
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
fn rejects_readonly_config_account() {
    let mut case = Case::valid();
    case.metas[CONFIG_INDEX].is_writable = false;
    case.expect_err(PushOracleError::AccountNotWritable);
}

#[test]
fn rejects_wrong_system_program_address() {
    let mut case = Case::valid();
    case.replace(
        SYSTEM_PROGRAM_INDEX,
        Address::new_unique(),
        system_account(1),
    );
    case.expect_err(PushOracleError::InvalidSystemProgram);
}

#[test]
fn rejects_program_account_not_at_program_id() {
    let mut case = Case::valid();
    case.replace(
        PROGRAM_INDEX,
        Address::new_unique(),
        create_program_account_loader_v3(&PROGRAM_ID),
    );
    case.expect_err(PushOracleError::InvalidProgramAccount);
}

#[test]
fn rejects_program_account_shorter_than_36_bytes() {
    let mut case = Case::valid();
    case.accounts[PROGRAM_INDEX]
        .1
        .data
        .truncate(UpgradeableLoaderState::size_of_program() - 1);
    case.expect_err(PushOracleError::InvalidProgramDataAddress);
}

#[test]
fn rejects_program_data_not_recorded_in_program_account() {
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
fn rejects_config_at_non_canonical_pda() {
    let mut case = Case::valid();
    case.replace(
        CONFIG_INDEX,
        non_canonical_pda(&[seeds::CONFIG], &PROGRAM_ID),
        Account::default(),
    );
    case.expect_err(PushOracleError::InvalidConfigAddress);
}

#[test]
fn rejects_initializing_twice() {
    let mollusk = mollusk();
    let first = Case::valid().run(&mollusk);
    assert_ok(&first);

    let mut case = Case::valid();
    case.accounts[CONFIG_INDEX].1 = resulting_account(&first, &config_address());
    case.expect_err(PushOracleError::AlreadyInitialized);
}
