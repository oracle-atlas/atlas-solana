//! Protocol definitions for the Atlas Pull Verifier Solana program.
//!
//! Multi-byte integers are little-endian, except `r` and `s` of signatures,
//! which are big-endian. Signers are 20-byte EVM addresses, stored as raw bytes.
#![no_std]
#![deny(missing_docs)]

pub mod error;
pub mod event;
pub mod instruction;
pub mod payload;
pub mod state;

/// Account discriminators (first byte of every program-owned account).
pub mod discriminator {
    /// Uninitialized / invalid.
    pub const UNINITIALIZED: u8 = 0;
    /// Global configuration.
    pub const CONFIG: u8 = 1;
}

/// PDA seeds.
pub mod seeds {
    /// Seed of the single Config PDA: `[b"config"]`.
    pub const CONFIG: &[u8] = b"config";
}

/// Length of a Solana address (public key) in bytes.
pub const ADDRESS_LEN: usize = 32;
/// The all-zero Solana address (the System Program ID). Cannot be the Owner.
pub const ZERO_ADDRESS: [u8; ADDRESS_LEN] = [0; ADDRESS_LEN];
/// Length of an EVM address in bytes. Signers are identified by EVM addresses.
pub const EVM_ADDRESS_LEN: usize = 20;
/// The all-zero EVM address. Marks an empty signer slot and cannot be a signer.
pub const ZERO_EVM_ADDRESS: [u8; EVM_ADDRESS_LEN] = [0; EVM_ADDRESS_LEN];
/// Maximum number of signers in Config, including those not yet active.
pub const MAX_SIGNERS: usize = 20;
/// Minimum number of signatures per payload, as set by `initialize`.
pub const INITIAL_THRESHOLD: u8 = 3;
/// Lowest threshold `set_threshold` accepts.
/// 1 lets a single signer approve a payload. The program allows it, but it is
/// not intended for production use.
pub const MIN_THRESHOLD: u8 = 1;
/// Highest threshold `set_threshold` accepts.
/// Half of `MAX_SIGNERS`, so a rotation that replaces every signer has room for
/// the old and the new ones at the same time.
pub const MAX_THRESHOLD: u8 = 10;
