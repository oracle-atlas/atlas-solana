//! `set_threshold` (5): sets the minimum number of signatures per payload.
//!
//! Data: `tag | threshold(1)`. The threshold may exceed the number of signers,
//! in which case no payload can be verified.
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
        event::{THRESHOLD_SET, THRESHOLD_SET_LEN},
        instruction::SET_THRESHOLD_LEN,
        MAX_THRESHOLD, MIN_THRESHOLD,
    },
    pinocchio::{AccountView, Address, ProgramResult},
};

pub fn process(program_id: &Address, accounts: &mut [AccountView], data: &[u8]) -> ProgramResult {
    // Checks the length and splits the fields in one step.
    let Ok(&[_, new_threshold]) = <&[u8; SET_THRESHOLD_LEN]>::try_from(data) else {
        return Err(custom(PullVerifierError::InvalidInstructionDataLength));
    };
    if !(MIN_THRESHOLD..=MAX_THRESHOLD).contains(&new_threshold) {
        return Err(custom(PullVerifierError::ThresholdOutOfRange));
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
    if new_threshold == config.threshold {
        return Err(custom(PullVerifierError::NewThresholdIsCurrentThreshold));
    }

    emit_threshold_set(config.threshold, new_threshold);
    config.threshold = new_threshold;
    Ok(())
}

/// Emits `THRESHOLD_SET | old_threshold(1) | new_threshold(1)`.
#[inline(always)]
fn emit_threshold_set(old_threshold: u8, new_threshold: u8) {
    let data: [u8; THRESHOLD_SET_LEN] = [THRESHOLD_SET, old_threshold, new_threshold];
    log::data(&data);
}
