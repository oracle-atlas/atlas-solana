//! Event tags and the error log tag (first byte of `sol_log_data` payloads).
//! Integers are little-endian. Feed IDs and addresses are raw bytes.

/// Batch price update: `count(1) | [feed_id(4) | aggregated_ts(6) | price(16)] × count`.
pub const PRICES_UPDATED: u8 = 0;
/// Initialized: `owner(32)`.
pub const INITIALIZED: u8 = 1;
/// Admin changed: `target(32) | enabled(1)`.
pub const ADMIN_SET: u8 = 2;
/// Reporter changed: `target(32) | enabled(1)`.
pub const REPORTER_SET: u8 = 3;
/// Owner transferred: `old_owner(32) | new_owner(32)`.
pub const OWNER_TRANSFERRED: u8 = 4;
/// Feed created: `feed_id(4) | decimals(1) | desc_len(1) | description(desc_len)`.
pub const FEED_CREATED: u8 = 5;
/// Feed closed: `feed_id(4) | recipient(32) | refunded_lamports(8)`.
pub const FEED_CLOSED: u8 = 6;
/// Error log tag, not an event. Written before an instruction fails:
/// `0xFF | error_code(4 LE) | error-specific params`.
pub const ERROR: u8 = 0xFF;

/// Length of the `initialized` event.
pub const INITIALIZED_LEN: usize = 1 + crate::ADDRESS_LEN;
/// Length of the `admin_set` and `reporter_set` events.
pub const ROLE_SET_LEN: usize = 1 + crate::ADDRESS_LEN + 1;
/// Length of the `owner_transferred` event.
pub const OWNER_TRANSFERRED_LEN: usize = 1 + 2 * crate::ADDRESS_LEN;
/// Length of the `feed_closed` event.
pub const FEED_CLOSED_LEN: usize = 1 + crate::FEED_ID_LEN + crate::ADDRESS_LEN + 8;
