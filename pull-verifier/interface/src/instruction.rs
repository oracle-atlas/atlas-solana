//! Instruction tags (first byte of instruction data) and data lengths.

/// Verify a signed price payload: `tag | payload`, see [`crate::payload`].
pub const VERIFY: u8 = 0;
/// One-time initialization by the upgrade authority.
pub const INITIALIZE: u8 = 1;
/// Add a signer, active at once or after a delay.
pub const ADD_SIGNER: u8 = 2;
/// Remove a signer at once, active or not.
pub const REMOVE_SIGNER: u8 = 3;
/// Transfer business ownership.
pub const TRANSFER_OWNER: u8 = 4;
/// Set the minimum number of signatures per payload.
pub const SET_THRESHOLD: u8 = 5;
/// Pause or resume all verification.
pub const SET_PAUSED: u8 = 6;

/// Data length of `initialize`: `tag` only.
pub const INITIALIZE_LEN: usize = 1;
/// Data length of `add_signer`: `tag | signer(20) | delay(4)`. `delay` is in
/// seconds.
pub const ADD_SIGNER_LEN: usize = 25;
/// Data length of `remove_signer`: `tag | signer(20)`.
pub const REMOVE_SIGNER_LEN: usize = 21;
/// Data length of `transfer_owner`: `tag | new_owner(32)`.
pub const TRANSFER_OWNER_LEN: usize = 33;
/// Data length of `set_threshold`: `tag | threshold(1)`.
pub const SET_THRESHOLD_LEN: usize = 2;
/// Data length of `set_paused`: `tag | paused(1)`. `paused` is 1 to pause, 0 to
/// resume.
pub const SET_PAUSED_LEN: usize = 2;
