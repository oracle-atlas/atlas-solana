//! `close_feed` (6): permanently closes a Feed and refunds its spare lamports.
//!
//! Data: `tag | feed_id(4)`.
//!
//! Accounts:
//! 0. Owner       — signer
//! 1. Config PDA  — read-only
//! 2. Rent sysvar — read-only
//! 3. Feed PDA    — writable
//! 4. Recipient   — writable, receives the refund, not owned by this program
//!
//! The Feed shrinks to the 1-byte closed record, which keeps its PDA from being
//! created or updated again. It keeps the minimum balance for that length, the
//! rest goes to the recipient.

use {
    crate::{
        accounts::load_config,
        error::{custom, PushOracleError},
        log,
    },
    atlas_push_oracle_interface::{
        discriminator,
        event::{FEED_CLOSED, FEED_CLOSED_LEN},
        instruction::CLOSE_FEED_LEN,
        state::{Feed, Pod, CLOSED_FEED_LEN},
        ADDRESS_LEN, FEED_ID_LEN,
    },
    pinocchio::{
        sysvars::rent::{Rent, RENT_ID},
        AccountView, Address, ProgramResult, UnsafeResize,
    },
};

pub fn process(program_id: &Address, accounts: &mut [AccountView], data: &[u8]) -> ProgramResult {
    let Ok(&[_, ref feed_id @ ..]) = <&[u8; CLOSE_FEED_LEN]>::try_from(data) else {
        return Err(custom(PushOracleError::InvalidInstructionDataLength));
    };

    let [owner, config, rent, feed, recipient] = accounts else {
        return Err(custom(PushOracleError::InvalidAccountCount));
    };
    if !owner.is_signer() {
        return Err(custom(PushOracleError::MissingSignature));
    }
    if !feed.is_writable() || !recipient.is_writable() {
        return Err(custom(PushOracleError::AccountNotWritable));
    }
    // Reading the Rent sysvar account is cheaper than the sysvar syscall.
    if rent.address() != &RENT_ID {
        return Err(custom(PushOracleError::InvalidRentSysvar));
    }
    // A refund to the Config or a closed Feed could never be withdrawn.
    // Open Feeds are rejected too, to keep the check simple.
    if recipient.owned_by(program_id) {
        return Err(custom(PushOracleError::InvalidRecipient));
    }

    // SAFETY: `config` is last used in the Owner check below, before any
    // account data is borrowed mutably.
    let config = unsafe { load_config(config, program_id) }?;
    if config.owner != *owner.address().as_array() {
        return Err(custom(PushOracleError::NotOwner));
    }

    if !feed.owned_by(program_id) {
        return Err(custom(PushOracleError::InvalidFeedOwner));
    }
    match feed.data_len() {
        Feed::LEN => {}
        CLOSED_FEED_LEN => {
            // SAFETY: no reference to the Feed data exists, and it is 1 byte long.
            let error = if unsafe { *feed.borrow_unchecked().get_unchecked(0) }
                == discriminator::CLOSED_FEED
            {
                PushOracleError::FeedClosed
            } else {
                // A 1-byte account created for this program outside it, not a
                // closed record.
                PushOracleError::InvalidFeedDiscriminator
            };
            return Err(custom(error));
        }
        _ => return Err(custom(PushOracleError::InvalidFeedDataLength)),
    }

    // SAFETY: the address check above makes this the Rent sysvar, whose data
    // the runtime keeps starting with `lamports_per_byte`. Nothing else
    // borrows it.
    let rent = unsafe { Rent::from_bytes_unchecked(rent.borrow_unchecked()) };
    let kept = rent.minimum_balance_unchecked(CLOSED_FEED_LEN);
    // A Feed holds more than the closed record's minimum. Saturating keeps the
    // whole balance if a rent increase ever breaks that.
    let refunded = feed.lamports().saturating_sub(kept);

    // SAFETY: nothing else references the Feed data, and its length was
    // checked above.
    let state = unsafe { Feed::from_bytes_mut_unchecked(feed.borrow_unchecked_mut()) };
    // A zeroed account of any length can be created for this program outside
    // it, so the owner and length alone do not prove it is a Feed.
    if state.discriminator != discriminator::FEED {
        return Err(custom(PushOracleError::InvalidFeedDiscriminator));
    }
    if state.feed_id != *feed_id {
        return Err(custom(PushOracleError::FeedIdMismatch));
    }
    state.discriminator = discriminator::CLOSED_FEED;
    // SAFETY: `state` is no longer used, so nothing references the Feed data,
    // and shrinking stays inside the account's allocation.
    unsafe { feed.resize(CLOSED_FEED_LEN) };
    feed.set_lamports(feed.lamports() - refunded);
    recipient.set_lamports(recipient.lamports() + refunded);

    emit_feed_closed(feed_id, recipient.address().as_array(), refunded);
    Ok(())
}

/// Emits `FEED_CLOSED | feed_id(4) | recipient(32) | refunded_lamports(8 LE)`.
#[inline(always)]
fn emit_feed_closed(feed_id: &[u8; FEED_ID_LEN], recipient: &[u8; ADDRESS_LEN], refunded: u64) {
    const RECIPIENT_START: usize = 1 + FEED_ID_LEN;
    const REFUNDED_START: usize = RECIPIENT_START + ADDRESS_LEN;
    let mut data = [0u8; FEED_CLOSED_LEN];
    data[0] = FEED_CLOSED;
    data[1..RECIPIENT_START].copy_from_slice(feed_id);
    data[RECIPIENT_START..REFUNDED_START].copy_from_slice(recipient);
    data[REFUNDED_START..].copy_from_slice(&refunded.to_le_bytes());
    log::data(&data);
}
