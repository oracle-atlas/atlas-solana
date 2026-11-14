//! Shared Mollusk test helpers.

use {
    atlas_push_oracle_interface::seeds,
    base64::{engine::general_purpose::STANDARD, Engine},
    mollusk_svm::{result::InstructionResult, Mollusk},
    solana_account::Account,
    solana_address::Address,
    solana_loader_v3_interface::state::UpgradeableLoaderState,
    solana_svm_log_collector::LogCollector,
};

/// Arbitrary program ID used in tests.
pub const PROGRAM_ID: Address = Address::new_from_array([0xA7; 32]);

/// Length of the placeholder program bytes after the ProgramData header.
const PROGRAM_BYTES_LEN: usize = 64;

/// Creates a Mollusk instance with the program loaded and logs captured.
/// The `.so` is found via `SBF_OUT_DIR`, set in `.cargo/config.toml`.
pub fn mollusk() -> Mollusk {
    let mut mollusk = Mollusk::new(&PROGRAM_ID, "atlas_push_oracle");
    mollusk.logger = Some(LogCollector::new_ref());
    mollusk
}

/// Decoded `Program data:` entries emitted by the last instruction.
pub fn take_events(mollusk: &Mollusk) -> Vec<Vec<u8>> {
    let logger = mollusk
        .logger
        .as_ref()
        .expect("Failed to get the log collector, Mollusk logger is not set");
    let events = logger
        .borrow()
        .get_recorded_content()
        .iter()
        .filter_map(|line| line.strip_prefix("Program data: "))
        .map(|b64| {
            STANDARD
                .decode(b64)
                .expect("Failed to decode event data as base64")
        })
        .collect();
    *logger.borrow_mut() = LogCollector::default();
    events
}

/// System-owned account with no data and the given lamports.
pub fn system_account(lamports: u64) -> Account {
    Account::new(lamports, 0, &solana_sdk_ids::system_program::id())
}

/// Returns the post-execution state of the account at `address`.
pub fn resulting_account(result: &InstructionResult, address: &Address) -> Account {
    result
        .get_account(address)
        .expect("Failed to find the account in the instruction result")
        .clone()
}

/// Canonical Config PDA.
pub fn config_address() -> Address {
    Address::find_program_address(&[seeds::CONFIG], &PROGRAM_ID).0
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

/// ProgramData address of `PROGRAM_ID`.
pub fn program_data_address() -> Address {
    Address::find_program_address(
        &[PROGRAM_ID.as_ref()],
        &solana_sdk_ids::bpf_loader_upgradeable::id(),
    )
    .0
}

/// Loader v3 ProgramData account with the given upgrade authority.
pub fn program_data_account(upgrade_authority: Option<Address>) -> Account {
    let mut data =
        vec![0; UpgradeableLoaderState::size_of_programdata_metadata() + PROGRAM_BYTES_LEN];
    write_program_data_state(&mut data, upgrade_authority);
    Account {
        lamports: 1_000_000_000,
        data,
        owner: solana_sdk_ids::bpf_loader_upgradeable::id(),
        executable: false,
        rent_epoch: 0,
    }
}

/// Loader v3 ProgramData account whose authority `previous` was removed.
/// Like the loader, `None` is written over the old state, so `previous`
/// stays in the authority bytes.
pub fn program_data_account_with_removed_authority(previous: Address) -> Account {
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
