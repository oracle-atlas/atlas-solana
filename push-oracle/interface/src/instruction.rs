//! Instruction tags (first byte of instruction data), data lengths and the
//! batch entry layout.

use crate::{state::Pod, FEED_ID_LEN, TIMESTAMP_LEN};

/// Batch price update.
pub const UPDATE_PRICES: u8 = 0;
/// One-time initialization by the upgrade authority.
pub const INITIALIZE: u8 = 1;
/// Add or remove an admin.
pub const SET_ADMIN: u8 = 2;
/// Add or remove a reporter.
pub const SET_REPORTER: u8 = 3;
/// Transfer business ownership.
pub const TRANSFER_OWNER: u8 = 4;
/// Create a feed PDA.
pub const CREATE_FEED: u8 = 5;
/// Permanently close a feed.
pub const CLOSE_FEED: u8 = 6;

/// Data length of `initialize`: `tag` only.
pub const INITIALIZE_LEN: usize = 1;

/// Length of one entry in a batch update:
/// `feed_id(4) | aggregated_ts(6) | price(16)`.
pub const UPDATE_ENTRY_LEN: usize = 26;
/// Header length of a batch update: `tag(1) | count(1)`.
pub const UPDATE_HEADER_LEN: usize = 2;
/// Data length of `set_admin` / `set_reporter`: `tag | target(32) | enabled(1)`.
pub const SET_ROLE_LEN: usize = 34;
/// Data length of `transfer_owner`: `tag | new_owner(32)`.
pub const TRANSFER_OWNER_LEN: usize = 33;
/// Minimum data length of `create_feed`:
/// `tag | feed_id(4) | decimals(1) | desc_len(1)`, followed by `desc_len` bytes.
pub const CREATE_FEED_MIN_LEN: usize = 7;
/// Data length of `close_feed`: `tag | feed_id(4)`.
pub const CLOSE_FEED_LEN: usize = 5;

/// One entry of a batch update, viewed in place over the instruction data.
#[repr(C)]
pub struct PriceUpdate {
    /// Feed ID, raw 4 bytes.
    pub feed_id: [u8; FEED_ID_LEN],
    /// Aggregation timestamp, u48 LE seconds.
    pub aggregated_ts: [u8; TIMESTAMP_LEN],
    /// Price, i128 LE.
    pub price: [u8; 16],
}

// SAFETY: `#[repr(C)]` with only byte-array fields.
unsafe impl Pod for PriceUpdate {
    const LEN: usize = UPDATE_ENTRY_LEN;
}

const _: () = {
    use core::mem::{align_of, size_of};

    assert!(size_of::<PriceUpdate>() == PriceUpdate::LEN);
    assert!(align_of::<PriceUpdate>() == 1);
};
