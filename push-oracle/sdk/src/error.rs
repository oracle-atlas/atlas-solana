use core::fmt;

/// Errors of loading a Feed account or reading its price.
///
/// Variant indexes are sequential from 0, codes add `CODE_BASE`. Never change or
/// reuse an index, only append.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SdkError {
    /// The account is not owned by the Atlas Push Oracle program.
    InvalidOwner = 0,
    /// The account data is not a Feed's length.
    InvalidDataLength = 1,
    /// The account data has a Feed's length but not its discriminator.
    InvalidDiscriminator = 2,
    /// The feed is permanently closed.
    FeedClosed = 3,
    /// The Feed holds another feed ID than the expected one.
    FeedIdMismatch = 4,
    /// The Feed has never been updated.
    NeverUpdated = 5,
    /// The price is older than the maximum age.
    PriceTooOld = 6,
}

impl SdkError {
    /// Base of the error codes, "AT" in ASCII, so program logs show `0x4154xxxx`.
    pub const CODE_BASE: u32 = 0x4154_0000;

    /// Error code, for example for `ProgramError::Custom(error.code())`.
    #[inline(always)]
    pub const fn code(self) -> u32 {
        Self::CODE_BASE + self as u32
    }
}

/// Readable message for off-chain code. On chain, return
/// `ProgramError::Custom(error.code())` instead, as printing the message with
/// `msg!` costs compute units and program size. Unused, it costs nothing.
impl fmt::Display for SdkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidOwner => "the account is not owned by the Atlas Push Oracle program",
            Self::InvalidDataLength => "the account data is not a Feed's length",
            Self::InvalidDiscriminator => "the account data is not a Feed",
            Self::FeedClosed => "the feed is permanently closed",
            Self::FeedIdMismatch => "the Feed holds another feed ID",
            Self::NeverUpdated => "the Feed has never been updated",
            Self::PriceTooOld => "the price is older than the maximum age",
        })
    }
}

impl core::error::Error for SdkError {}
