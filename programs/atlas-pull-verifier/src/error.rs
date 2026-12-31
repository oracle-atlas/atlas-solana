//! Error conversion.

pub use atlas_pull_verifier_interface::error::PullVerifierError;
use pinocchio::error::ProgramError;

/// Converts an error into `ProgramError::Custom(code)`.
#[inline(always)]
pub fn custom(error: PullVerifierError) -> ProgramError {
    ProgramError::Custom(error.code())
}
