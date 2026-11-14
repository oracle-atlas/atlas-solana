//! Program error codes, for the Atlas team's diagnostics (unused by SDKs).
//!
//! Codes are sequential from 0. Never change or reuse a code, only append.
//! Errors documented with params emit an error event before failing:
//! `0xFF | code(4 LE) | params` ([`crate::event::ERROR`]).

/// Atlas Push Oracle program errors (returned as `ProgramError::Custom(code)`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushOracleError {
    /// Unknown instruction tag, or empty instruction data.
    InvalidInstruction = 0,
    /// Instruction data length does not match the instruction.
    InvalidInstructionDataLength = 1,
    /// Number of accounts does not match the instruction.
    InvalidAccountCount = 2,
    /// A required signer did not sign.
    MissingSignature = 3,
    /// An account that must be writable is not.
    AccountNotWritable = 4,
    /// The System Program account is not the System Program.
    InvalidSystemProgram = 5,
    /// The Program account is not this program.
    InvalidProgramAccount = 6,
    /// The ProgramData account is not the one recorded in the Program account.
    InvalidProgramDataAddress = 7,
    /// The program has no upgrade authority.
    ProgramNotUpgradeable = 8,
    /// The signer is not the program's upgrade authority.
    NotUpgradeAuthority = 9,
    /// The Config account is not the canonical Config PDA.
    InvalidConfigAddress = 10,
    /// The Config account already exists.
    AlreadyInitialized = 11,
}

impl PushOracleError {
    /// Numeric error code.
    #[inline(always)]
    pub const fn code(self) -> u32 {
        self as u32
    }
}
