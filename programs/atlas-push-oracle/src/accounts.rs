//! Account loading and validation shared by instructions.
//!
//! The Config loaders check the owner, length and discriminator, but not the
//! address. Only `initialize` writes the Config discriminator, and only at the
//! canonical PDA, so any account passing these checks is the Config PDA.

use {
    crate::error::{custom, PushOracleError},
    atlas_push_oracle_interface::{
        discriminator,
        state::{Config, Pod},
    },
    pinocchio::{error::ProgramError, AccountView, Address},
};

/// Validates `config` as the Config account and views its data.
///
/// # Safety
///
/// No mutable reference to the account's data may exist while the result is
/// in use.
#[inline(always)]
pub unsafe fn load_config<'a>(
    config: &'a AccountView,
    program_id: &Address,
) -> Result<&'a Config, ProgramError> {
    check_config_account(config, program_id)?;
    // SAFETY: the caller guarantees no mutable reference exists, and the
    // length was checked above.
    let config = unsafe { Config::from_bytes_unchecked(config.borrow_unchecked()) };
    if config.discriminator != discriminator::CONFIG {
        return Err(custom(PushOracleError::InvalidConfigAccount));
    }
    Ok(config)
}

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
    check_config_account(config, program_id)?;
    // SAFETY: the caller guarantees exclusive access, and the length was
    // checked above.
    let config = unsafe { Config::from_bytes_mut_unchecked(config.borrow_unchecked_mut()) };
    if config.discriminator != discriminator::CONFIG {
        return Err(custom(PushOracleError::InvalidConfigAccount));
    }
    Ok(config)
}

/// Checks the owner and length of the Config account.
#[inline(always)]
fn check_config_account(config: &AccountView, program_id: &Address) -> Result<(), ProgramError> {
    if !config.owned_by(program_id) || config.data_len() != Config::LEN {
        return Err(custom(PushOracleError::InvalidConfigAccount));
    }
    Ok(())
}
