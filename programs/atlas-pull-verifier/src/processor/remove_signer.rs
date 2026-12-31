//! `remove_signer` (3): removes a signer at once, active or not.
//!
//! Data: `tag | signer(20)`. Fewer signers than the threshold may remain, in
//! which case no payload can be verified.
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
        event::{SIGNER_REMOVED, SIGNER_REMOVED_LEN},
        instruction::REMOVE_SIGNER_LEN,
        state::SignerEntry,
        EVM_ADDRESS_LEN, ZERO_EVM_ADDRESS,
    },
    pinocchio::{AccountView, Address, ProgramResult},
};

pub fn process(program_id: &Address, accounts: &mut [AccountView], data: &[u8]) -> ProgramResult {
    // Checks the length and splits the fields in one step.
    let Ok(&[_, signer @ ..]) = <&[u8; REMOVE_SIGNER_LEN]>::try_from(data) else {
        return Err(custom(PullVerifierError::InvalidInstructionDataLength));
    };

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
    // at 0, and only `add_signer` increases it, checking the capacity first.
    let signers = unsafe { config.signers.get_unchecked_mut(..len) };
    let Some(index) = signers.iter().position(|entry| entry.signer == signer) else {
        return Err(custom(PullVerifierError::SignerNotFound));
    };

    // Swap remove. Signers stay contiguous, their order is not part of the
    // protocol.
    let last = len - 1;
    // SAFETY: `index < len` since it was found among the signers, and
    // `last < len` since a signer was found, so `len >= 1`.
    let removed = unsafe {
        let removed = *signers.get_unchecked(index);
        *signers.get_unchecked_mut(index) = *signers.get_unchecked(last);
        *signers.get_unchecked_mut(last) = SignerEntry {
            signer: ZERO_EVM_ADDRESS,
            active_at: [0; 8],
        };
        removed
    };
    config.signer_count -= 1;

    emit_signer_removed(&removed);
    Ok(())
}

/// Emits `SIGNER_REMOVED | signer(20) | active_at(8)`.
#[inline(always)]
fn emit_signer_removed(removed: &SignerEntry) {
    let mut data = [0u8; SIGNER_REMOVED_LEN];
    data[0] = SIGNER_REMOVED;
    data[1..1 + EVM_ADDRESS_LEN].copy_from_slice(&removed.signer);
    data[1 + EVM_ADDRESS_LEN..].copy_from_slice(&removed.active_at);
    log::data(&data);
}
