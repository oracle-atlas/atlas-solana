//! `transfer_owner` (4): hands the business Owner role to a new address.
//!
//! Data: `tag | new_owner(32)`. Takes effect at once, the new Owner does not
//! sign. The program's upgrade authority is not changed.
//!
//! Accounts:
//! 0. Owner      — signer
//! 1. Config PDA — writable

use {
    crate::{
        accounts::load_config_mut,
        error::{custom, PullVerifierError},
        log,
    },
    atlas_pull_verifier_interface::{
        event::{OWNER_TRANSFERRED, OWNER_TRANSFERRED_LEN},
        instruction::TRANSFER_OWNER_LEN,
        ADDRESS_LEN, ZERO_ADDRESS,
    },
    pinocchio::{AccountView, Address, ProgramResult},
};

pub fn process(program_id: &Address, accounts: &mut [AccountView], data: &[u8]) -> ProgramResult {
    // Checks the length and splits the fields in one step.
    let Ok(&[_, new_owner @ ..]) = <&[u8; TRANSFER_OWNER_LEN]>::try_from(data) else {
        return Err(custom(PullVerifierError::InvalidInstructionDataLength));
    };
    if new_owner == ZERO_ADDRESS {
        return Err(custom(PullVerifierError::ZeroAddressNotAllowed));
    }

    let [owner, config] = accounts else {
        return Err(custom(PullVerifierError::InvalidAccountCount));
    };
    if !owner.is_signer() {
        return Err(custom(PullVerifierError::MissingSignature));
    }
    if !config.is_writable() {
        return Err(custom(PullVerifierError::AccountNotWritable));
    }

    // SAFETY: Config is the only account whose data this instruction borrows.
    let config = unsafe { load_config_mut(config, program_id) }?;
    if config.owner != *owner.address().as_array() {
        return Err(custom(PullVerifierError::NotOwner));
    }
    if new_owner == config.owner {
        return Err(custom(PullVerifierError::NewOwnerIsCurrentOwner));
    }

    emit_owner_transferred(&config.owner, &new_owner);
    config.owner = new_owner;
    Ok(())
}

/// Emits `OWNER_TRANSFERRED | old_owner(32) | new_owner(32)`.
#[inline(always)]
fn emit_owner_transferred(old_owner: &[u8; ADDRESS_LEN], new_owner: &[u8; ADDRESS_LEN]) {
    let mut data = [0u8; OWNER_TRANSFERRED_LEN];
    data[0] = OWNER_TRANSFERRED;
    data[1..1 + ADDRESS_LEN].copy_from_slice(old_owner);
    data[1 + ADDRESS_LEN..].copy_from_slice(new_owner);
    log::data(&data);
}
