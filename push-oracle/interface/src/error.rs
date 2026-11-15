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
    /// The account passed as the System Program has the wrong address.
    InvalidSystemProgram = 5,
    /// The Program account's address is not this program's ID.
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
    /// The `enabled` flag is neither 0 nor 1.
    InvalidEnabledFlag = 12,
    /// The all-zero address cannot be the Owner, an Admin or a Reporter.
    ZeroAddressNotAllowed = 13,
    /// The Config account has the wrong owner, length or discriminator.
    InvalidConfigAccount = 14,
    /// The signer is not the Owner recorded in Config.
    NotOwner = 15,
    /// The address already holds this role.
    RoleAlreadyAssigned = 16,
    /// All slots of this role are taken.
    RoleCapacityFull = 17,
    /// The address does not hold this role.
    RoleNotFound = 18,
    /// The new Owner is already the Owner.
    NewOwnerIsCurrentOwner = 19,
    /// The description is longer than 16 bytes.
    DescriptionTooLong = 20,
    /// The signer is not an Admin.
    NotAdmin = 21,
    /// The Feed account is not the canonical Feed PDA of the feed ID.
    InvalidFeedAddress = 22,
    /// The Feed account already exists.
    FeedAlreadyExists = 23,
    /// The feed was closed and cannot be created again.
    FeedClosed = 24,
}

impl PushOracleError {
    /// Numeric error code.
    #[inline(always)]
    pub const fn code(self) -> u32 {
        self as u32
    }
}
