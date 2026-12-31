//! Event tags (first byte of `sol_log_data` payloads).
//!
//! Each tag equals the tag of the instruction that emits it. Never change or
//! reuse a tag.

/// Initialized: `owner(32)`.
pub const INITIALIZED: u8 = 1;

/// Length of the `initialized` event.
pub const INITIALIZED_LEN: usize = 1 + crate::ADDRESS_LEN;
