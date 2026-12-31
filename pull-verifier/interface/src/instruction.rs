//! Instruction tags (first byte of instruction data) and data lengths.

/// One-time initialization by the upgrade authority.
pub const INITIALIZE: u8 = 1;

/// Data length of `initialize`: `tag` only.
pub const INITIALIZE_LEN: usize = 1;
