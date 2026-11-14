//! `initialize` (1): creates the Config PDA with the upgrade authority as Owner.
//!
//! Accounts:
//! 0. upgrade authority — signer, writable, pays the Config rent
//! 1. Config PDA        — writable
//! 2. this program      — read-only
//! 3. ProgramData       — read-only
//! 4. System Program    — read-only

use {
    crate::{
        error::{custom, PushOracleError},
        event,
    },
    atlas_push_oracle_interface::{
        discriminator,
        event::{INITIALIZED, INITIALIZED_LEN},
        instruction::INITIALIZE_LEN,
        seeds,
        state::{Config, Pod},
        ADDRESS_LEN,
    },
    pinocchio::{
        cpi::{Seed, Signer},
        AccountView, Address, ProgramResult,
    },
};

/// Loader v3 `UpgradeableLoaderState::Program` (bincode):
/// `tag u32 (=2) | programdata_address [u8; 32]`.
/// The tag is not checked. The account is this program and only the loader writes it.
const PROGRAMDATA_ADDRESS_OFFSET: usize = 4;
const PROGRAM_LEN: usize = PROGRAMDATA_ADDRESS_OFFSET + ADDRESS_LEN;

/// Loader v3 `UpgradeableLoaderState::ProgramData` header (bincode):
/// `tag u32 (=3) | slot u64 | Option tag u8 | upgrade_authority [u8; 32]`.
/// Owner, tag and length are not checked. The address comes from the Program
/// account, so the loader created and wrote it.
const PROGRAM_DATA_OPTION_OFFSET: usize = 12;
const PROGRAM_DATA_AUTHORITY_OFFSET: usize = 13;
const PROGRAM_DATA_HEADER_LEN: usize = PROGRAM_DATA_AUTHORITY_OFFSET + ADDRESS_LEN;

pub fn process(program_id: &Address, accounts: &mut [AccountView], data: &[u8]) -> ProgramResult {
    if data.len() != INITIALIZE_LEN {
        return Err(custom(PushOracleError::InvalidInstructionDataLength));
    }
    let [authority, config, program, program_data, system_program] = accounts else {
        return Err(custom(PushOracleError::InvalidAccountCount));
    };

    if !authority.is_signer() {
        return Err(custom(PushOracleError::MissingSignature));
    }
    if !authority.is_writable() || !config.is_writable() {
        return Err(custom(PushOracleError::AccountNotWritable));
    }
    if system_program.address() != &pinocchio_system::ID {
        return Err(custom(PushOracleError::InvalidSystemProgram));
    }

    // The signer must be the current upgrade authority of this program.
    // The loader-written Program account points to its ProgramData, which
    // saves deriving the ProgramData PDA.
    if program.address() != program_id {
        return Err(custom(PushOracleError::InvalidProgramAccount));
    }

    // SAFETY: no mutable reference to this account's data exists.
    let program = unsafe { program.borrow_unchecked() };
    if program.get(PROGRAMDATA_ADDRESS_OFFSET..PROGRAM_LEN) != Some(program_data.address().as_ref())
    {
        return Err(custom(PushOracleError::InvalidProgramDataAddress));
    }

    // SAFETY: no mutable reference to this account's data exists.
    let program_data = unsafe { program_data.borrow_unchecked() };
    // SAFETY: ProgramData is always longer than its header, so the reads
    // below are in bounds.
    let (has_authority, upgrade_authority) = unsafe {
        (
            *program_data.get_unchecked(PROGRAM_DATA_OPTION_OFFSET),
            program_data.get_unchecked(PROGRAM_DATA_AUTHORITY_OFFSET..PROGRAM_DATA_HEADER_LEN),
        )
    };
    // Old authority bytes remain after the authority is removed, so the
    // Option tag must be checked first.
    if has_authority != 1 {
        return Err(custom(PushOracleError::ProgramNotUpgradeable));
    }
    if upgrade_authority != authority.address().as_ref() {
        return Err(custom(PushOracleError::NotUpgradeAuthority));
    }

    // Config must be the canonical PDA and not yet created.
    let (expected_config, bump) = Address::find_program_address(&[seeds::CONFIG], program_id);
    if config.address() != &expected_config {
        return Err(custom(PushOracleError::InvalidConfigAddress));
    }
    if config.data_len() != 0 {
        return Err(custom(PushOracleError::AlreadyInitialized));
    }

    // Create the account. Tolerates a pre-funded address
    // (CreateAccount, or Transfer → Assign → resize in place).
    let bump = [bump];
    let signer_seeds = [Seed::from(seeds::CONFIG), Seed::from(&bump)];
    pinocchio_system::create_program_account_with_minimum_balance_signed(
        config,
        Config::LEN,
        program_id,
        authority,
        None,
        &[Signer::from(&signer_seeds)],
    )?;

    // New account data is zero-initialized: role counts and slots are already 0.
    // SAFETY: no other reference to this account's data exists, and the account
    // was just created with `Config::LEN` bytes.
    let config_state = unsafe { Config::from_bytes_mut_unchecked(config.borrow_unchecked_mut()) };
    config_state.discriminator = discriminator::CONFIG;
    config_state.owner = *authority.address().as_array();

    emit_initialized(authority.address());
    Ok(())
}

/// Emits `INITIALIZED | owner(32)`.
#[inline(always)]
fn emit_initialized(owner: &Address) {
    let mut data = [0u8; INITIALIZED_LEN];
    data[0] = INITIALIZED;
    data[1..].copy_from_slice(owner.as_ref());
    event::emit(&data);
}
