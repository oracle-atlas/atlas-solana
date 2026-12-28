//! Program error codes, for the Atlas team's diagnostics (unused by SDKs).
//!
//! Codes are sequential from 0. Never change or reuse a code, only append.
//! Errors documented with params write an error log before failing:
//! `0xFF | code(4 LE) | params` ([`crate::event::ERROR`]). In `update_prices`,
//! `feed_id(4)` is the feed ID in the failing entry and `address(32)` the
//! address of the account passed for it.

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
    /// Params in `update_prices`, for a Feed: `feed_id(4) | address(32)`.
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
    /// The feed is closed and cannot be created, updated or closed again.
    /// Params in `update_prices`: `feed_id(4) | address(32)`.
    FeedClosed = 24,
    /// The signer is not a Reporter.
    NotReporter = 25,
    /// The account passed as a Feed is not owned by this program.
    /// Params in `update_prices`: `feed_id(4) | address(32)`.
    InvalidFeedOwner = 26,
    /// The entry's feed ID differs from the one stored in the Feed account.
    /// Params in `update_prices`: `feed_id(4) | address(32)`.
    FeedIdMismatch = 27,
    /// The entry's aggregated timestamp is not after the stored one.
    /// Params: `feed_id(4) | aggregated_ts(6) | stored_ts(6)`.
    StaleTimestamp = 28,
    /// The entry's aggregated timestamp is at least 60 seconds after the Clock time.
    /// Params: `feed_id(4) | aggregated_ts(6) | clock_ts(6)`.
    TimestampTooFarInFuture = 29,
    /// The account passed as the Clock sysvar has the wrong address.
    InvalidClockSysvar = 30,
    /// The update count is 0 or does not match the instruction data length.
    InvalidUpdateCount = 31,
    /// The account passed as a Feed is owned by this program, but its length is
    /// neither a Feed's nor a closed feed's.
    /// Params in `update_prices`: `feed_id(4) | address(32)`.
    InvalidFeedDataLength = 32,
    /// The refund recipient is owned by this program, like the Config or a Feed.
    InvalidRecipient = 33,
    /// The account passed as the Rent sysvar has the wrong address.
    InvalidRentSysvar = 34,
    /// The account passed as a Feed has a Feed's or closed record's length but
    /// the wrong discriminator, like a zeroed account created for this program.
    /// Params in `update_prices`: `feed_id(4) | address(32)`.
    InvalidFeedDiscriminator = 35,
}

impl PushOracleError {
    /// Numeric error code.
    #[inline(always)]
    pub const fn code(self) -> u32 {
        self as u32
    }
}
