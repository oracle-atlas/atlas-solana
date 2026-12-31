//! `set_paused` (6): pauses or resumes all verification.
//!
//! Data: `tag | paused(1)`. `paused` is 1 to pause, 0 to resume. Only `verify`
//! is paused, the Owner can still use all other instructions.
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
        event::{PAUSED_SET, PAUSED_SET_LEN},
        instruction::SET_PAUSED_LEN,
    },
    pinocchio::{AccountView, Address, ProgramResult},
};

pub fn process(program_id: &Address, accounts: &mut [AccountView], data: &[u8]) -> ProgramResult {
    // Checks the length and splits the fields in one step.
    let Ok(&[_, new_paused]) = <&[u8; SET_PAUSED_LEN]>::try_from(data) else {
        return Err(custom(PullVerifierError::InvalidInstructionDataLength));
    };
    if new_paused > 1 {
        return Err(custom(PullVerifierError::InvalidPausedFlag));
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
    if new_paused == config.paused {
        return Err(custom(PullVerifierError::NewPausedIsCurrentPaused));
    }

    config.paused = new_paused;

    emit_paused_set(new_paused);
    Ok(())
}

/// Emits `PAUSED_SET | paused(1)`.
#[inline(always)]
fn emit_paused_set(paused: u8) {
    let data: [u8; PAUSED_SET_LEN] = [PAUSED_SET, paused];
    log::data(&data);
}
