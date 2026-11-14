//! Error conversion.

pub use atlas_push_oracle_interface::error::PushOracleError;
use pinocchio::error::ProgramError;

/// Converts an error into `ProgramError::Custom(code)`.
#[inline(always)]
pub fn custom(error: PushOracleError) -> ProgramError {
    ProgramError::Custom(error.code())
}
