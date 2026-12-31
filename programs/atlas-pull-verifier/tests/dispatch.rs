//! Instruction dispatch tests (Mollusk).

mod setup;

use {atlas_pull_verifier_interface::error::PullVerifierError, setup::*};

impl Case {
    /// A call with `data` and no accounts.
    fn with_data(data: Vec<u8>) -> Self {
        Self {
            data,
            metas: vec![],
            accounts: vec![],
        }
    }
}

#[test]
fn rejects_empty_instruction_data() {
    Case::with_data(vec![]).expect_err(PullVerifierError::InvalidInstruction);
}

#[test]
fn rejects_unknown_instruction_tag() {
    for tag in [7, 0xFF] {
        Case::with_data(vec![tag]).expect_err(PullVerifierError::InvalidInstruction);
    }
}
