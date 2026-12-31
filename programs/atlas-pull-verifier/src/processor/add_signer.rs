//! `add_signer` (2): adds a signer, active at once or after a delay.
//!
//! Data: `tag | signer(20) | delay(4)`. `delay` is u32 LE seconds, 0 to
//! activate at once. A delayed signer becomes active without another
//! transaction.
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
        event::{SIGNER_ADDED, SIGNER_ADDED_LEN},
        instruction::ADD_SIGNER_LEN,
        state::SignerEntry,
        EVM_ADDRESS_LEN, MAX_SIGNERS, ZERO_EVM_ADDRESS,
    },
    pinocchio::{
        sysvars::{clock::Clock, Sysvar},
        AccountView, Address, ProgramResult,
    },
};

pub fn process(program_id: &Address, accounts: &mut [AccountView], data: &[u8]) -> ProgramResult {
    // Checks the length and splits the fields in one step.
    let Ok(&[_, signer @ .., delay0, delay1, delay2, delay3]) =
        <&[u8; ADD_SIGNER_LEN]>::try_from(data)
    else {
        return Err(custom(PullVerifierError::InvalidInstructionDataLength));
    };
    let delay = u32::from_le_bytes([delay0, delay1, delay2, delay3]);
    if signer == ZERO_EVM_ADDRESS {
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

    let len = config.signer_count as usize;
    // SAFETY: the count never exceeds the slot capacity. `initialize` leaves it
    // at 0, and only this instruction increases it, checking the capacity first.
    let signers = unsafe { config.signers.get_unchecked(..len) };
    if signers.iter().any(|entry| entry.signer == signer) {
        return Err(custom(PullVerifierError::SignerAlreadyExists));
    }
    if len == MAX_SIGNERS {
        return Err(custom(PullVerifierError::SignerCapacityFull));
    }

    // Cannot overflow: the Clock time is far below `i64::MAX - u32::MAX`.
    let active_at = (Clock::get()?.unix_timestamp + i64::from(delay)).to_le_bytes();
    // SAFETY: `len < MAX_SIGNERS` was checked above.
    unsafe { *config.signers.get_unchecked_mut(len) = SignerEntry { signer, active_at } };
    config.signer_count += 1;

    emit_signer_added(&signer, &active_at);
    Ok(())
}

/// Emits `SIGNER_ADDED | signer(20) | active_at(8)`.
#[inline(always)]
fn emit_signer_added(signer: &[u8; EVM_ADDRESS_LEN], active_at: &[u8; 8]) {
    let mut data = [0u8; SIGNER_ADDED_LEN];
    data[0] = SIGNER_ADDED;
    data[1..1 + EVM_ADDRESS_LEN].copy_from_slice(signer);
    data[1 + EVM_ADDRESS_LEN..].copy_from_slice(active_at);
    log::data(&data);
}
