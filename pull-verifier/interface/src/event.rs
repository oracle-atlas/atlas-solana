//! Event tags (first byte of `sol_log_data` payloads).
//!
//! Each tag equals the tag of the instruction that emits it. Never change or
//! reuse a tag.

/// Initialized: `owner(32)`.
pub const INITIALIZED: u8 = 1;
/// Signer added: `signer(20) | active_at(8)`. `active_at` is the Clock time
/// from which the signer is active, the time of this event if it had no delay.
pub const SIGNER_ADDED: u8 = 2;

/// Length of the `initialized` event.
pub const INITIALIZED_LEN: usize = 1 + crate::ADDRESS_LEN;
/// Length of the `signer_added` event.
pub const SIGNER_ADDED_LEN: usize = 1 + crate::EVM_ADDRESS_LEN + 8;
