//! `create_feed` (5): creates the Feed PDA of a feed ID, paid by an Admin.
//!
//! Data: `tag | feed_id(4) | decimals(1) | desc_len(1) | description(desc_len)`.
//! `desc_len` is at most 16. The description is stored zero padded and is not
//! validated as UTF-8. The `FEED_CREATED` event is this data unchanged.
//!
//! Accounts:
//! 0. Admin          — signer, writable, pays the Feed rent
//! 1. Config PDA     — read-only
//! 2. Feed PDA       — writable
//! 3. System Program — read-only

use {
    crate::{
        accounts::load_config,
        error::{custom, PushOracleError},
        event,
    },
    atlas_push_oracle_interface::{
        discriminator,
        event::FEED_CREATED,
        instruction::{CREATE_FEED, CREATE_FEED_MIN_LEN},
        state::{Feed, Pod, CLOSED_FEED_LEN},
        DESCRIPTION_LEN,
    },
    pinocchio::{
        cpi::{Seed, Signer},
        AccountView, Address, ProgramResult,
    },
};

// The event is the instruction data itself: same tag, same layout.
const _: () = assert!(FEED_CREATED == CREATE_FEED);

pub fn process(program_id: &Address, accounts: &mut [AccountView], data: &[u8]) -> ProgramResult {
    let Some((&[_, ref feed_id @ .., decimals, desc_len], description)) =
        data.split_first_chunk::<CREATE_FEED_MIN_LEN>()
    else {
        return Err(custom(PushOracleError::InvalidInstructionDataLength));
    };
    let desc_len = desc_len as usize;
    if desc_len > DESCRIPTION_LEN {
        return Err(custom(PushOracleError::DescriptionTooLong));
    }
    if description.len() != desc_len {
        return Err(custom(PushOracleError::InvalidInstructionDataLength));
    }

    let [admin, config, feed, system_program] = accounts else {
        return Err(custom(PushOracleError::InvalidAccountCount));
    };
    if !admin.is_signer() {
        return Err(custom(PushOracleError::MissingSignature));
    }
    if !admin.is_writable() || !feed.is_writable() {
        return Err(custom(PushOracleError::AccountNotWritable));
    }
    if system_program.address() != &pinocchio_system::ID {
        return Err(custom(PushOracleError::InvalidSystemProgram));
    }

    // SAFETY: no account data is borrowed mutably at this point.
    let config = unsafe { load_config(config, program_id) }?;
    // SAFETY: the count never exceeds the slot capacity. `initialize` leaves
    // it at 0, and only `set_admin` changes it, checking the capacity first.
    let admins = unsafe { config.admins.get_unchecked(..config.admin_count as usize) };
    if !admins.contains(admin.address().as_array()) {
        return Err(custom(PushOracleError::NotAdmin));
    }

    // The canonical PDA keeps one Feed per feed ID.
    let (expected_feed, bump) = Address::find_program_address(&[feed_id], program_id);
    if feed.address() != &expected_feed {
        return Err(custom(PushOracleError::InvalidFeedAddress));
    }
    // Only this program can allocate the PDA, and only `close_feed` shrinks it
    // to the closed length, so the data length tells the state.
    match feed.data_len() {
        0 => {}
        CLOSED_FEED_LEN => return Err(custom(PushOracleError::FeedClosed)),
        _ => return Err(custom(PushOracleError::FeedAlreadyExists)),
    }

    // Creates the account. A pre-funded address is topped up to rent exemption.
    let bump = [bump];
    let signer_seeds = [Seed::from(feed_id), Seed::from(&bump)];
    pinocchio_system::create_program_account_with_minimum_balance_signed(
        feed,
        Feed::LEN,
        program_id,
        admin,
        None,
        &[Signer::from(&signer_seeds)],
    )?;

    // SAFETY: no other reference to this account's data exists, and the account
    // was just created with `Feed::LEN` bytes.
    let feed_state = unsafe { Feed::from_bytes_mut_unchecked(feed.borrow_unchecked_mut()) };
    feed_state.discriminator = discriminator::FEED;
    feed_state.feed_id = *feed_id;
    feed_state.decimals = decimals;
    feed_state.description[..desc_len].copy_from_slice(description);

    event::emit(data);
    Ok(())
}
