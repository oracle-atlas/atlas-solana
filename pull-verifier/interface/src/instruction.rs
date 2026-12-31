//! Instruction tags (first byte of instruction data) and data lengths.

/// One-time initialization by the upgrade authority.
pub const INITIALIZE: u8 = 1;
/// Add a signer, active at once or after a delay.
pub const ADD_SIGNER: u8 = 2;
/// Remove a signer at once, active or not.
pub const REMOVE_SIGNER: u8 = 3;

/// Data length of `initialize`: `tag` only.
pub const INITIALIZE_LEN: usize = 1;
/// Data length of `add_signer`: `tag | signer(20) | delay(4)`. `delay` is in
/// seconds.
pub const ADD_SIGNER_LEN: usize = 25;
/// Data length of `remove_signer`: `tag | signer(20)`.
pub const REMOVE_SIGNER_LEN: usize = 21;
