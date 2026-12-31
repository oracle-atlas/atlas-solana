//! Account loading and validation shared by instructions.
//!
//! The Config loader checks the owner, length and discriminator, but not the
//! address. Only `initialize` writes the Config discriminator, and only at the
//! canonical PDA, so any account passing these checks is the Config PDA.

use {
    crate::error::{custom, PullVerifierError},
    atlas_pull_verifier_interface::{
        discriminator,
        state::{Config, Pod},
    },
    pinocchio::{error::ProgramError, AccountView, Address},
};

/// Validates `config` as the Config account and views its data mutably.
///
/// # Safety
///
/// No other reference to the account's data may exist while the result is
/// in use.
#[inline(always)]
pub unsafe fn load_config_mut<'a>(
    config: &'a mut AccountView,
    program_id: &Address,
) -> Result<&'a mut Config, ProgramError> {
    if !config.owned_by(program_id) || config.data_len() != Config::LEN {
        return Err(custom(PullVerifierError::InvalidConfigAccount));
    }
    // SAFETY: the caller guarantees exclusive access, and the length was
    // checked above.
    let config = unsafe { Config::from_bytes_mut_unchecked(config.borrow_unchecked_mut()) };
    if config.discriminator != discriminator::CONFIG {
        return Err(custom(PullVerifierError::InvalidConfigAccount));
    }
    Ok(config)
}
