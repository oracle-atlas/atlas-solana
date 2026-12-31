//! Program error codes, for the Atlas team's diagnostics.
//!
//! Codes are sequential from 0. Never change or reuse a code, only append.

/// Atlas Pull Verifier program errors (returned as `ProgramError::Custom(code)`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullVerifierError {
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
    /// The all-zero address cannot be a signer or the Owner.
    ZeroAddressNotAllowed = 12,
    /// The Config account has the wrong owner, length or discriminator.
    InvalidConfigAccount = 13,
    /// The transaction signer is not the Owner recorded in Config.
    NotOwner = 14,
    /// The address is already in the signer list, active or not.
    SignerAlreadyExists = 15,
    /// All signer slots are taken.
    SignerCapacityFull = 16,
    /// The address to remove is not in the signer list.
    SignerNotFound = 17,
    /// The threshold is not in `MIN_THRESHOLD..=MAX_THRESHOLD`.
    ThresholdOutOfRange = 18,
    /// The new threshold is the same as the current one.
    NewThresholdIsCurrentThreshold = 19,
    /// The new Owner is already the Owner.
    NewOwnerIsCurrentOwner = 20,
    /// The `paused` flag is neither 0 nor 1.
    InvalidPausedFlag = 21,
    /// The new `paused` flag is the same as the current one.
    NewPausedIsCurrentPaused = 22,
}

impl PullVerifierError {
    /// Numeric error code.
    #[inline(always)]
    pub const fn code(self) -> u32 {
        self as u32
    }
}
