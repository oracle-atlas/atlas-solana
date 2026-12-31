//! Event tags and the error log tag (first byte of `sol_log_data` payloads).
//!
//! Each event tag equals the tag of the instruction that emits it. `verify` emits
//! no event. Never change or reuse a tag.

/// Initialized: `owner(32)`.
pub const INITIALIZED: u8 = 1;
/// Signer added: `signer(20) | active_at(8)`. `active_at` is the Clock time
/// from which the signer is active, the time of this event if it had no delay.
pub const SIGNER_ADDED: u8 = 2;
/// Signer removed: `signer(20) | active_at(8)`. `active_at` is the value
/// recorded when the signer was added, not the time of removal. If it is later
/// than the time of this event, the signer was never active.
pub const SIGNER_REMOVED: u8 = 3;
/// Owner transferred: `old_owner(32) | new_owner(32)`.
pub const OWNER_TRANSFERRED: u8 = 4;
/// Threshold set: `old_threshold(1) | new_threshold(1)`.
pub const THRESHOLD_SET: u8 = 5;
/// Paused set: `paused(1)`, 1 if verification was paused, 0 if resumed.
pub const PAUSED_SET: u8 = 6;
/// Error log tag, not an event. Written before an instruction fails:
/// `0xFF | error_code(4 LE) | error-specific params`.
pub const ERROR: u8 = 0xFF;

/// Length of the `initialized` event.
pub const INITIALIZED_LEN: usize = 1 + crate::ADDRESS_LEN;
/// Length of the `signer_added` event.
pub const SIGNER_ADDED_LEN: usize = 1 + crate::EVM_ADDRESS_LEN + 8;
/// Length of the `signer_removed` event.
pub const SIGNER_REMOVED_LEN: usize = 1 + crate::EVM_ADDRESS_LEN + 8;
/// Length of the `owner_transferred` event.
pub const OWNER_TRANSFERRED_LEN: usize = 1 + 2 * crate::ADDRESS_LEN;
/// Length of the `threshold_set` event.
pub const THRESHOLD_SET_LEN: usize = 1 + 2;
/// Length of the `paused_set` event.
pub const PAUSED_SET_LEN: usize = 1 + 1;
