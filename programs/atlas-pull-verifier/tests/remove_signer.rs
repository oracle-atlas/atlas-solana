//! `remove_signer` instruction tests (Mollusk).

mod setup;

use {
    atlas_pull_verifier_interface::{
        error::PullVerifierError, event, instruction::REMOVE_SIGNER, EVM_ADDRESS_LEN, MAX_SIGNERS,
        ZERO_EVM_ADDRESS,
    },
    setup::*,
    solana_address::Address,
    solana_instruction::AccountMeta,
};

// Different `active_at` values, so the tests fail if an address ends up with
// another signer's `active_at`.
const A: SignerWithActiveAt = ([0xAA; EVM_ADDRESS_LEN], CLOCK_TS - 2);
const B: SignerWithActiveAt = ([0xBB; EVM_ADDRESS_LEN], CLOCK_TS - 1);
/// Not yet active.
const C: SignerWithActiveAt = ([0xCC; EVM_ADDRESS_LEN], CLOCK_TS + 1);

// Account positions in `remove_signer`.
const OWNER_INDEX: usize = 0;
const CONFIG_INDEX: usize = 1;

impl Case {
    /// A `remove_signer` call on a Config that already has `existing_signers`.
    fn remove_signer_call(
        existing_signers: &[SignerWithActiveAt],
        signer: [u8; EVM_ADDRESS_LEN],
    ) -> Self {
        let mut data = vec![REMOVE_SIGNER];
        data.extend_from_slice(&signer);
        Self {
            data,
            metas: vec![
                AccountMeta::new_readonly(OWNER, true),
                AccountMeta::new(config_address(), false),
            ],
            accounts: vec![
                (OWNER, system_account(0)),
                (config_address(), config_account(OWNER, existing_signers)),
            ],
        }
    }

    /// A valid call that removes `A` from `A, B, C`.
    fn valid() -> Self {
        Self::remove_signer_call(&[A, B, C], A.0)
    }
}

/// Expected `SIGNER_REMOVED` event.
fn signer_removed_event((signer, active_at): SignerWithActiveAt) -> Vec<u8> {
    let mut event = vec![event::SIGNER_REMOVED];
    event.extend_from_slice(&signer);
    event.extend_from_slice(&active_at.to_le_bytes());
    event
}

#[test]
fn removes_signer_by_moving_last_signer_into_its_slot() {
    let mollusk = mollusk();
    let result = Case::valid().run(&mollusk);
    assert_ok(&result);
    assert_signers(&result, &[C, B]);
    assert_eq!(take_events(&mollusk), vec![signer_removed_event(A)]);
}

#[test]
fn removes_signer_in_last_used_slot() {
    let result = Case::remove_signer_call(&[A, B], B.0).run(&mollusk());
    assert_ok(&result);
    assert_signers(&result, &[A]);
}

#[test]
fn removes_signer_that_is_not_yet_active() {
    let mollusk = mollusk();
    let result = Case::remove_signer_call(&[C, A], C.0).run(&mollusk);
    assert_ok(&result);
    assert_signers(&result, &[A]);
    assert_eq!(take_events(&mollusk), vec![signer_removed_event(C)]);
}

#[test]
fn removes_only_signer_leaving_list_empty() {
    let result = Case::remove_signer_call(&[A], A.0).run(&mollusk());
    assert_ok(&result);
    assert_signers(&result, &[]);
}

#[test]
fn removes_signer_when_all_slots_are_taken() {
    let mut signers = active_signers(MAX_SIGNERS);
    let result = Case::remove_signer_call(&signers, signers[0].0).run(&mollusk());
    assert_ok(&result);
    signers.swap_remove(0);
    assert_signers(&result, &signers);
}

#[test]
fn accepts_writable_owner() {
    // Writable when the Owner also pays the transaction fee.
    let mut case = Case::valid();
    case.metas[OWNER_INDEX].is_writable = true;
    assert_ok(&case.run(&mollusk()));
}

#[test]
fn rejects_data_not_21_bytes() {
    let mut case = Case::valid();
    case.data.push(0);
    case.expect_err(PullVerifierError::InvalidInstructionDataLength);

    case = Case::valid();
    case.data.pop();
    case.expect_err(PullVerifierError::InvalidInstructionDataLength);
}

#[test]
fn rejects_fewer_than_two_accounts() {
    let mut case = Case::valid();
    case.metas.pop();
    case.accounts.pop();
    case.expect_err(PullVerifierError::InvalidAccountCount);
}

#[test]
fn rejects_more_than_two_accounts() {
    let mut case = Case::valid();
    let extra = Address::new_unique();
    case.metas.push(AccountMeta::new_readonly(extra, false));
    case.accounts.push((extra, system_account(1)));
    case.expect_err(PullVerifierError::InvalidAccountCount);
}

#[test]
fn rejects_owner_that_did_not_sign() {
    let mut case = Case::valid();
    case.metas[OWNER_INDEX].is_signer = false;
    case.expect_err(PullVerifierError::MissingSignature);
}

#[test]
fn rejects_readonly_config_account() {
    let mut case = Case::valid();
    case.metas[CONFIG_INDEX].is_writable = false;
    case.expect_err(PullVerifierError::AccountNotWritable);
}

#[test]
fn rejects_config_not_owned_by_program() {
    let mut case = Case::valid();
    case.accounts[CONFIG_INDEX].1.owner = solana_sdk_ids::system_program::id();
    case.expect_err(PullVerifierError::InvalidConfigAccount);
}

#[test]
fn rejects_config_with_wrong_data_length() {
    let mut case = Case::valid();
    case.accounts[CONFIG_INDEX].1.data.push(0);
    case.expect_err(PullVerifierError::InvalidConfigAccount);
}

#[test]
fn rejects_config_with_wrong_discriminator() {
    let mut case = Case::valid();
    case.accounts[CONFIG_INDEX].1.data[0] = 0;
    case.expect_err(PullVerifierError::InvalidConfigAccount);
}

#[test]
fn rejects_transaction_signer_that_is_not_config_owner() {
    let mut case = Case::valid();
    case.replace(OWNER_INDEX, Address::new_unique(), system_account(0));
    case.expect_err(PullVerifierError::NotOwner);
}

#[test]
fn rejects_removing_address_that_is_not_a_signer() {
    let case = Case::remove_signer_call(&[A, B], C.0);
    case.expect_err(PullVerifierError::SignerNotFound);

    let case = Case::remove_signer_call(&[], C.0);
    case.expect_err(PullVerifierError::SignerNotFound);
}

#[test]
fn rejects_removing_zero_address() {
    // Free slots hold the zero address but are not signers.
    let case = Case::remove_signer_call(&[A, B], ZERO_EVM_ADDRESS);
    case.expect_err(PullVerifierError::SignerNotFound);
}
