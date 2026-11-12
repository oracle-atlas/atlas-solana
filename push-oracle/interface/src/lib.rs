//! Protocol definitions for the Atlas Push Oracle Solana program.
//!
//! All multi-byte integers are little-endian. Feed IDs are opaque raw 4-byte
//! values. Timestamps are unsigned 48-bit seconds.
#![no_std]
#![deny(missing_docs)]

/// Account discriminators (first byte of every program-owned account).
pub mod discriminator {
    /// Uninitialized / invalid.
    pub const UNINITIALIZED: u8 = 0;
    /// Active price feed.
    pub const FEED: u8 = 1;
    /// Global configuration (roles).
    pub const CONFIG: u8 = 2;
    /// Permanently closed feed record.
    pub const CLOSED_FEED: u8 = 3;
}

/// PDA seeds.
pub mod seeds {
    /// Seed of the single Config PDA: `[b"config"]`.
    pub const CONFIG: &[u8] = b"config";
    // Feed PDA seeds are the raw 4-byte feed ID with no prefix: `[feed_id]`.
}

/// Length of a feed ID in bytes.
pub const FEED_ID_LEN: usize = 4;
/// Length of an address (public key) in bytes.
pub const ADDRESS_LEN: usize = 32;
/// Length of a 48-bit timestamp in bytes.
pub const TIMESTAMP_LEN: usize = 6;
/// Maximum value of a 48-bit timestamp.
pub const TIMESTAMP_MAX: u64 = (1 << 48) - 1;
/// Fixed length of the feed description field.
pub const DESCRIPTION_LEN: usize = 16;
/// An update's aggregated timestamp must be strictly less than
/// `Clock.unix_timestamp + MAX_FUTURE_SECS`.
pub const MAX_FUTURE_SECS: u64 = 60;

/// Config account layout (803 bytes, no reserved space).
pub mod config {
    use super::ADDRESS_LEN;

    /// Maximum number of reporters.
    pub const MAX_REPORTERS: usize = 20;
    /// Maximum number of admins.
    pub const MAX_ADMINS: usize = 4;

    /// Offset of the discriminator (= 2).
    pub const DISCRIMINATOR: usize = 0;
    /// Offset of `reporter_count: u8`.
    pub const REPORTER_COUNT: usize = 1;
    /// Offset of `reporters: [[u8; 32]; MAX_REPORTERS]`.
    pub const REPORTERS: usize = 2;
    /// Offset of `owner: [u8; 32]`.
    pub const OWNER: usize = REPORTERS + MAX_REPORTERS * ADDRESS_LEN;
    /// Offset of `admin_count: u8`.
    pub const ADMIN_COUNT: usize = OWNER + ADDRESS_LEN;
    /// Offset of `admins: [[u8; 32]; MAX_ADMINS]`.
    pub const ADMINS: usize = ADMIN_COUNT + 1;
    /// Total account length.
    pub const LEN: usize = ADMINS + MAX_ADMINS * ADDRESS_LEN;
}

/// Feed account layout (90 bytes).
pub mod feed {
    use super::{DESCRIPTION_LEN, FEED_ID_LEN, TIMESTAMP_LEN};

    /// Offset of the discriminator (= 1).
    pub const DISCRIMINATOR: usize = 0;
    /// Offset of `feed_id: [u8; 4]`.
    pub const FEED_ID: usize = 1;
    /// Offset of `aggregated_ts: u48` (reporter supplied).
    pub const AGGREGATED_TS: usize = FEED_ID + FEED_ID_LEN;
    /// Offset of `price: i128`.
    pub const PRICE: usize = AGGREGATED_TS + TIMESTAMP_LEN;
    /// Offset of `decimals: u8`.
    pub const DECIMALS: usize = PRICE + 16;
    /// Offset of `onchain_ts: u48` (from Clock).
    pub const ONCHAIN_TS: usize = DECIMALS + 1;
    /// Offset of `onchain_slot: u64` (from Clock).
    pub const ONCHAIN_SLOT: usize = ONCHAIN_TS + TIMESTAMP_LEN;
    /// Offset of `description: [u8; 16]` (UTF-8, zero padded).
    pub const DESCRIPTION: usize = ONCHAIN_SLOT + 8;
    /// Offset of the 32-byte reserved area.
    pub const RESERVED: usize = DESCRIPTION + DESCRIPTION_LEN;
    /// Length of the reserved area.
    pub const RESERVED_LEN: usize = 32;
    /// Total account length.
    pub const LEN: usize = RESERVED + RESERVED_LEN;
    /// Length of a permanently closed feed record (single discriminator byte).
    pub const CLOSED_LEN: usize = 1;
}

/// Instruction tags (first byte of instruction data).
pub mod instruction {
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
}

/// Event tags (first byte of `sol_log_data` payloads).
pub mod event {
    /// Batch price update: followed by the raw update entries.
    pub const PRICES_UPDATED: u8 = 0;
    /// Initialized: `owner(32)`.
    pub const INITIALIZED: u8 = 1;
    /// Admin changed: `target(32) | enabled(1)`.
    pub const ADMIN_SET: u8 = 2;
    /// Reporter changed: `target(32) | enabled(1)`.
    pub const REPORTER_SET: u8 = 3;
    /// Owner transferred: `old_owner(32) | new_owner(32)`.
    pub const OWNER_TRANSFERRED: u8 = 4;
    /// Feed created: `feed_id(4) | decimals(1) | description(16)`.
    pub const FEED_CREATED: u8 = 5;
    /// Feed closed: `feed_id(4) | recipient(32) | refunded_lamports(8)`.
    pub const FEED_CLOSED: u8 = 6;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_matches_design() {
        assert_eq!(config::OWNER, 642);
        assert_eq!(config::ADMIN_COUNT, 674);
        assert_eq!(config::ADMINS, 675);
        assert_eq!(config::LEN, 803);

        assert_eq!(feed::AGGREGATED_TS, 5);
        assert_eq!(feed::PRICE, 11);
        assert_eq!(feed::DECIMALS, 27);
        assert_eq!(feed::ONCHAIN_TS, 28);
        assert_eq!(feed::ONCHAIN_SLOT, 34);
        assert_eq!(feed::DESCRIPTION, 42);
        assert_eq!(feed::RESERVED, 58);
        assert_eq!(feed::LEN, 90);
    }
}
