//! Signed price payload, the data of `verify` after the tag.
//!
//! `feed_count(1) | feeds(27 × feed_count) | signatures(65 × K)`
//!
//! - Feed: `feed_id(4) | price(16, i128) | decimals(1) | timestamp(6, u48)`.
//!   Feed IDs are raw bytes, timestamps are in seconds.
//! - Signature: secp256k1 ECDSA as in Ethereum, `r(32) | s(32) | v(1)`, with `r`
//!   and `s` big-endian, `s` in the lower half of the curve order and `v` 27 or
//!   28.
//!
//! Every signature signs `keccak256(feed_count | feeds)`, with no prefix. K is
//! not stored but follows from the payload length, and must be in
//! `threshold..=MAX_SIGNATURES`.

/// Length of the feed count in bytes.
pub const FEED_COUNT_LEN: usize = 1;
/// Length of one feed in bytes.
pub const FEED_LEN: usize = 27;
/// Length of one secp256k1 signature in bytes: `r(32) | s(32) | v(1)`.
pub const SIGNATURE_LEN: usize = 65;
/// Maximum number of signatures per payload.
pub const MAX_SIGNATURES: usize = 10;
/// Added to the recovery ID (0 or 1) to get `v`.
pub const RECOVERY_ID_OFFSET: u8 = 27;

// A payload can carry as many signatures as any accepted threshold requires.
const _: () = assert!(crate::MAX_THRESHOLD as usize <= MAX_SIGNATURES);
