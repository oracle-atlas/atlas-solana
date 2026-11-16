//! `update_prices` (0): writes a batch of prices signed by a Reporter. The hot path.
//!
//! Data: `tag | count(1) | [feed_id(4) | aggregated_ts(6) | price(16)] × count`,
//! with `count > 0`. The `PRICES_UPDATED` event is this data unchanged.
//!
//! Accounts:
//! 0. Reporter     — signer
//! 1. Config PDA   — read-only
//! 2. Clock sysvar — read-only
//! 3. Feed PDAs    — writable, the `i`-th one for the `i`-th entry
//!
//! A failing entry fails the whole batch. A feed may repeat in a batch, its
//! entries then apply in order.

use {
    crate::{
        accounts::load_config,
        error::{custom, PushOracleError},
        log,
    },
    atlas_push_oracle_interface::{
        discriminator,
        event::{ERROR, PRICES_UPDATED},
        instruction::{PriceUpdate, UPDATE_ENTRY_LEN, UPDATE_HEADER_LEN, UPDATE_PRICES},
        state::{Feed, Pod, CLOSED_FEED_LEN},
        ADDRESS_LEN, FEED_ID_LEN, MAX_FUTURE_SECS, TIMESTAMP_LEN,
    },
    pinocchio::{
        error::ProgramError,
        sysvars::clock::{Clock, CLOCK_ID},
        AccountView, Address, ProgramResult,
    },
};

/// Length of the error log header: `ERROR | code(4 LE)`.
const ERROR_HEADER_LEN: usize = 1 + 4;
/// Length of an entry error log up to `feed_id(4)`.
const ENTRY_ERROR_HEADER_LEN: usize = ERROR_HEADER_LEN + FEED_ID_LEN;

/// Offset of `aggregated_ts` in an entry.
const ENTRY_TS_OFFSET: usize = core::mem::offset_of!(PriceUpdate, aggregated_ts);
/// Offset of `aggregated_ts` in a Feed.
const FEED_TS_OFFSET: usize = core::mem::offset_of!(Feed, aggregated_ts);
// `read_u48_single_load` reads the 2 bytes before each timestamp.
const _: () = assert!(ENTRY_TS_OFFSET >= 2 && FEED_TS_OFFSET >= 2);

// The event is the instruction data itself: same tag, same layout.
const _: () = assert!(PRICES_UPDATED == UPDATE_PRICES);

pub fn process(program_id: &Address, accounts: &mut [AccountView], data: &[u8]) -> ProgramResult {
    let Some((&[_, count], entries)) = data.split_first_chunk::<UPDATE_HEADER_LEN>() else {
        return Err(custom(PushOracleError::InvalidInstructionDataLength));
    };
    let count = count as usize;
    if count == 0 || entries.len() != count * UPDATE_ENTRY_LEN {
        return Err(custom(PushOracleError::InvalidUpdateCount));
    }
    // SAFETY: `entries` holds exactly `count` entries of `PriceUpdate::LEN`
    // bytes. `PriceUpdate` has alignment 1 and accepts any bit pattern.
    let updates: &[PriceUpdate] =
        unsafe { core::slice::from_raw_parts(entries.as_ptr().cast(), count) };

    let [reporter, config, clock, feeds @ ..] = accounts else {
        return Err(custom(PushOracleError::InvalidAccountCount));
    };
    if feeds.len() != count {
        return Err(custom(PushOracleError::InvalidAccountCount));
    }
    if !reporter.is_signer() {
        return Err(custom(PushOracleError::MissingSignature));
    }
    // Reading the Clock sysvar account is cheaper than the sysvar syscall.
    if clock.address() != &CLOCK_ID {
        return Err(custom(PushOracleError::InvalidClockSysvar));
    }

    // SAFETY: `config` is last used in the Reporter check below, before any
    // account data is borrowed mutably.
    let config = unsafe { load_config(config, program_id) }?;
    // SAFETY: the count never exceeds the slot capacity. `initialize` leaves
    // it at 0, and only `set_reporter` changes it, checking the capacity first.
    let reporters = unsafe {
        config
            .reporters
            .get_unchecked(..config.reporter_count as usize)
    };
    if !reporters.contains(reporter.address().as_array()) {
        return Err(custom(PushOracleError::NotReporter));
    }

    // SAFETY: the address check above makes this the Clock sysvar, whose data
    // the runtime keeps as an aligned 40-byte `Clock` that nothing else borrows.
    let clock = unsafe { Clock::from_bytes_unchecked(clock.borrow_unchecked()) };
    // The Clock time is positive and far below 2^48 seconds.
    let clock_ts = clock.unix_timestamp as u64;
    let [b0, b1, b2, b3, b4, b5, _, _] = clock_ts.to_le_bytes();
    let onchain_ts: [u8; TIMESTAMP_LEN] = [b0, b1, b2, b3, b4, b5];
    let onchain_slot = clock.slot.to_le_bytes();
    let future_limit = clock_ts + MAX_FUTURE_SECS;

    for i in 0..count {
        // SAFETY: `updates` holds exactly `count` entries, checked above.
        let update = unsafe { updates.get_unchecked(i) };
        // SAFETY: `feeds` holds exactly `count` accounts, checked above.
        let feed = unsafe { feeds.get_unchecked_mut(i) };
        if !feed.is_writable() {
            return Err(account_error(
                PushOracleError::AccountNotWritable,
                &update.feed_id,
                feed.address().as_array(),
            ));
        }
        if !feed.owned_by(program_id) {
            return Err(account_error(
                PushOracleError::InvalidFeedOwner,
                &update.feed_id,
                feed.address().as_array(),
            ));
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
                    // A 1-byte account created for this program outside it,
                    // not a closed record.
                    PushOracleError::InvalidFeedDiscriminator
                };
                return Err(account_error(
                    error,
                    &update.feed_id,
                    feed.address().as_array(),
                ));
            }
            _ => {
                return Err(account_error(
                    PushOracleError::InvalidFeedDataLength,
                    &update.feed_id,
                    feed.address().as_array(),
                ))
            }
        }

        // SAFETY: this reference ends with the iteration, so a repeated Feed is
        // never borrowed twice at once. The length was checked above.
        let state = unsafe { Feed::from_bytes_mut_unchecked(feed.borrow_unchecked_mut()) };
        // A zeroed account of any length can be created for this program outside
        // it, so the owner and length alone do not prove it is a Feed.
        if state.discriminator != discriminator::FEED {
            return Err(account_error(
                PushOracleError::InvalidFeedDiscriminator,
                &update.feed_id,
                feed.address().as_array(),
            ));
        }
        if state.feed_id != update.feed_id {
            return Err(account_error(
                PushOracleError::FeedIdMismatch,
                &update.feed_id,
                feed.address().as_array(),
            ));
        }
        // SAFETY: the 8 bytes read are the last 2 of `feed_id` and the
        // timestamp, inside the entry.
        let aggregated_ts = unsafe {
            read_u48_single_load(update as *const PriceUpdate as *const u8, ENTRY_TS_OFFSET)
        };
        // SAFETY: the 8 bytes read are the last 2 of `feed_id` and the
        // timestamp, inside the Feed data, whose length was checked above.
        let stored_ts =
            unsafe { read_u48_single_load(state as *const Feed as *const u8, FEED_TS_OFFSET) };
        if aggregated_ts <= stored_ts {
            return Err(timestamp_error(
                PushOracleError::StaleTimestamp,
                update,
                &state.aggregated_ts,
            ));
        }
        if aggregated_ts >= future_limit {
            return Err(timestamp_error(
                PushOracleError::TimestampTooFarInFuture,
                update,
                &onchain_ts,
            ));
        }

        state.aggregated_ts = update.aggregated_ts;
        state.price = update.price;
        state.onchain_ts = onchain_ts;
        state.onchain_slot = onchain_slot;
    }

    log::data(data);
    Ok(())
}

/// Reads the u48 timestamp at `offset` from `base` with one 8-byte load that
/// starts 2 bytes earlier, then shifts those 2 low bytes out.
///
/// SBF loads only 1, 2, 4 or 8 bytes. The usual way (`state::read_u48`) loads
/// the low 4 bytes and the high 2 bytes separately, shifts the high part and
/// combines them: 4 instructions. This way takes 2: one load and one shift.
/// Each entry reads two timestamps, and the shorter code also leaves registers
/// free for the loop, measured at about 9 CU less per entry.
///
/// The 2 extra bytes belong to the field before the timestamp (`feed_id`).
/// Little-endian puts them in the low 16 bits, which the shift drops.
///
/// # Safety
///
/// This reads the 8 bytes `base[offset - 2..offset + 6]`. The caller must
/// ensure `offset >= 2` and that these 8 bytes lie inside one valid object.
#[inline(always)]
unsafe fn read_u48_single_load(base: *const u8, offset: usize) -> u64 {
    base.add(offset - 2).cast::<u64>().read_unaligned() >> 16
}

/// Converts an error of the account passed for the batch entry of `feed_id`,
/// first writing the error log `ERROR | code(4 LE) | feed_id(4) | address(32)`.
#[cold]
#[inline(never)]
fn account_error(
    error: PushOracleError,
    feed_id: &[u8; FEED_ID_LEN],
    address: &[u8; ADDRESS_LEN],
) -> ProgramError {
    let mut data = [0u8; ENTRY_ERROR_HEADER_LEN + ADDRESS_LEN];
    write_entry_error_header(&mut data, error, feed_id);
    data[ENTRY_ERROR_HEADER_LEN..].copy_from_slice(address);
    log::data(&data);
    custom(error)
}

/// Converts a timestamp error of the batch `entry`, first writing the error
/// log `ERROR | code(4 LE) | feed_id(4) | aggregated_ts(6) | compared_ts(6)`.
/// Takes the whole entry so the hot loop keeps no extra pointer for it.
#[cold]
#[inline(never)]
fn timestamp_error(
    error: PushOracleError,
    entry: &PriceUpdate,
    compared_ts: &[u8; TIMESTAMP_LEN],
) -> ProgramError {
    const AGGREGATED_TS_END: usize = ENTRY_ERROR_HEADER_LEN + TIMESTAMP_LEN;
    let mut data = [0u8; AGGREGATED_TS_END + TIMESTAMP_LEN];
    write_entry_error_header(&mut data, error, &entry.feed_id);
    data[ENTRY_ERROR_HEADER_LEN..AGGREGATED_TS_END].copy_from_slice(&entry.aggregated_ts);
    data[AGGREGATED_TS_END..].copy_from_slice(compared_ts);
    log::data(&data);
    custom(error)
}

/// Writes `ERROR | code(4 LE) | feed_id(4)` at the start of `data`.
#[inline(always)]
fn write_entry_error_header(data: &mut [u8], error: PushOracleError, feed_id: &[u8; FEED_ID_LEN]) {
    data[0] = ERROR;
    data[1..ERROR_HEADER_LEN].copy_from_slice(&error.code().to_le_bytes());
    data[ERROR_HEADER_LEN..ENTRY_ERROR_HEADER_LEN].copy_from_slice(feed_id);
}
