//! Protocol definitions for the Atlas Push Oracle Solana program.
//!
//! All multi-byte integers are little-endian. Feed IDs are opaque raw 4-byte
//! values. Timestamps are unsigned 48-bit seconds.
#![no_std]
#![deny(missing_docs)]

pub mod error;
pub mod event;
pub mod instruction;
pub mod state;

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

/// Program address, the same on every cluster.
pub mod program_id {
    use crate::ADDRESS_LEN;

    /// `J8u7gVafu4yji2d4WJHSzsgAg2yP1FKMiaY8mLXzHqYC`, the devnet test deployment,
    /// standing in until the release address replaces it.
    pub const ID: [u8; ADDRESS_LEN] = [
        254, 156, 171, 149, 4, 59, 229, 231, 244, 132, 16, 98, 161, 88, 202, 15, 199, 252, 52, 40,
        221, 150, 153, 231, 187, 58, 118, 241, 199, 109, 207, 97,
    ];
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
/// The all-zero address (the System Program ID). Marks an empty role slot
/// and cannot be the Owner, an Admin or a Reporter.
pub const ZERO_ADDRESS: [u8; ADDRESS_LEN] = [0; ADDRESS_LEN];
/// Length of a 48-bit timestamp in bytes.
pub const TIMESTAMP_LEN: usize = 6;
/// Maximum value of a 48-bit timestamp.
pub const TIMESTAMP_MAX: u64 = (1 << 48) - 1;
/// Fixed length of the feed description field.
pub const DESCRIPTION_LEN: usize = 16;
/// Maximum number of reporters.
pub const MAX_REPORTERS: usize = 20;
/// Maximum number of admins.
pub const MAX_ADMINS: usize = 4;
/// An update's aggregated timestamp must be strictly less than
/// `Clock.unix_timestamp + MAX_FUTURE_SECS`.
pub const MAX_FUTURE_SECS: u64 = 60;
