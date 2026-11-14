//! `set_admin` (2) and `set_reporter` (3): adds or removes one role holder.
//!
//! Data: `tag | target(32) | enabled(1)`. `enabled` is 1 to add, 0 to remove.
//!
//! Accounts:
//! 0. Owner      — signer
//! 1. Config PDA — writable

use {
    crate::{
        error::{custom, PushOracleError},
        event,
    },
    atlas_push_oracle_interface::{
        discriminator,
        event::{ADMIN_SET, REPORTER_SET, ROLE_SET_LEN},
        instruction::{SET_ADMIN, SET_REPORTER, SET_ROLE_LEN},
        state::{Config, Pod},
        ZERO_ADDRESS,
    },
    pinocchio::{AccountView, Address, ProgramResult},
};

// The event is the instruction data itself: same tags, same layout.
const _: () = {
    assert!(ADMIN_SET == SET_ADMIN);
    assert!(REPORTER_SET == SET_REPORTER);
    assert!(ROLE_SET_LEN == SET_ROLE_LEN);
};

/// Role changed by the instruction.
#[derive(Clone, Copy)]
pub enum Role {
    Admin,
    Reporter,
}

pub fn process(
    program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
    role: Role,
) -> ProgramResult {
    // Checks the length and splits the fields in one step.
    let Ok(&[_, target @ .., enabled]) = <&[u8; SET_ROLE_LEN]>::try_from(data) else {
        return Err(custom(PushOracleError::InvalidInstructionDataLength));
    };
    let enabled = match enabled {
        0 => false,
        1 => true,
        _ => return Err(custom(PushOracleError::InvalidEnabledFlag)),
    };
    if target == ZERO_ADDRESS {
        return Err(custom(PushOracleError::ZeroAddressNotAllowed));
    }

    let [owner, config] = accounts else {
        return Err(custom(PushOracleError::InvalidAccountCount));
    };
    if !owner.is_signer() {
        return Err(custom(PushOracleError::MissingSignature));
    }
    if !config.is_writable() {
        return Err(custom(PushOracleError::AccountNotWritable));
    }

    // Only `initialize` writes the Config discriminator, and only at the
    // canonical PDA, so the address is not checked.
    if !config.owned_by(program_id) || config.data_len() != Config::LEN {
        return Err(custom(PushOracleError::InvalidConfigAccount));
    }
    // SAFETY: no other reference to this account's data exists, and its length
    // was checked above.
    let config = unsafe { Config::from_bytes_mut_unchecked(config.borrow_unchecked_mut()) };
    if config.discriminator != discriminator::CONFIG {
        return Err(custom(PushOracleError::InvalidConfigAccount));
    }
    if config.owner != *owner.address().as_array() {
        return Err(custom(PushOracleError::NotOwner));
    }

    let (count, slots) = match role {
        Role::Admin => (&mut config.admin_count, &mut config.admins[..]),
        Role::Reporter => (&mut config.reporter_count, &mut config.reporters[..]),
    };
    let len = *count as usize;
    // SAFETY: the count never exceeds the slot capacity. `initialize` leaves it
    // at 0, and only this instruction changes it, checking the capacity first.
    let holders = unsafe { slots.get_unchecked(..len) };
    let position = holders.iter().position(|holder| holder == &target);

    if enabled {
        if position.is_some() {
            return Err(custom(PushOracleError::RoleAlreadyAssigned));
        }
        if len == slots.len() {
            return Err(custom(PushOracleError::RoleCapacityFull));
        }
        // SAFETY: `len < slots.len()` was checked above.
        unsafe { *slots.get_unchecked_mut(len) = target };
        *count += 1;
    } else {
        let Some(index) = position else {
            return Err(custom(PushOracleError::RoleNotFound));
        };
        // Swap remove. Holders stay contiguous, their order is not part of the
        // protocol.
        let last = len - 1;
        // SAFETY: `index < len` since it was found among the holders, and
        // `last < len` since a holder was found, so `len >= 1`.
        unsafe {
            *slots.get_unchecked_mut(index) = *slots.get_unchecked(last);
            *slots.get_unchecked_mut(last) = ZERO_ADDRESS;
        }
        *count -= 1;
    }

    // `ADMIN_SET` or `REPORTER_SET` event, identical to the validated
    // instruction data.
    event::emit(data);
    Ok(())
}
