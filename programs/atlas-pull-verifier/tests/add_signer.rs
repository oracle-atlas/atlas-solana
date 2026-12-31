//! `add_signer` instruction tests (Mollusk).

mod setup;

use {
    atlas_pull_verifier_interface::{
        error::PullVerifierError, event, instruction::ADD_SIGNER, EVM_ADDRESS_LEN, MAX_SIGNERS,
        ZERO_EVM_ADDRESS,
    },
    mollusk_svm::result::InstructionResult,
    setup::*,
    solana_address::Address,
    solana_instruction::AccountMeta,
};

const OWNER: Address = Address::new_from_array([0x11; 32]);
/// Signer added by the tests, not in `active_signers`.
const NEW_SIGNER: [u8; EVM_ADDRESS_LEN] = [0xEE; EVM_ADDRESS_LEN];

// Account positions in `add_signer`.
const OWNER_INDEX: usize = 0;
const CONFIG_INDEX: usize = 1;

impl Case {
    /// An `add_signer` call on a Config that already has `existing_signers`.
    fn add_signer_call(
        existing_signers: &[([u8; EVM_ADDRESS_LEN], i64)],
        signer: [u8; EVM_ADDRESS_LEN],
        delay: u32,
    ) -> Self {
        let mut data = vec![ADD_SIGNER];
        data.extend_from_slice(&signer);
        data.extend_from_slice(&delay.to_le_bytes());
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

    /// A valid call that adds `NEW_SIGNER` to an empty list without delay.
    fn valid() -> Self {
        Self::add_signer_call(&[], NEW_SIGNER, 0)
    }
}

/// Asserts Config has exactly `expected` signers, in order, and is otherwise
/// unchanged.
fn assert_signers(result: &InstructionResult, expected: &[([u8; EVM_ADDRESS_LEN], i64)]) {
    let config = resulting_account(result, &config_address());
    assert_eq!(config.data, config_account(OWNER, expected).data);
}

/// Expected `SIGNER_ADDED` event.
fn signer_added_event(signer: [u8; EVM_ADDRESS_LEN], active_at: i64) -> Vec<u8> {
    let mut event = vec![event::SIGNER_ADDED];
    event.extend_from_slice(&signer);
    event.extend_from_slice(&active_at.to_le_bytes());
    event
}

#[test]
fn adds_signer_active_at_once() {
    let mollusk = mollusk();
    let result = Case::valid().run(&mollusk);
    assert_ok(&result);
    assert_signers(&result, &[(NEW_SIGNER, CLOCK_TS)]);
    assert_eq!(
        take_events(&mollusk),
        vec![signer_added_event(NEW_SIGNER, CLOCK_TS)]
    );
}

#[test]
fn adds_signer_active_after_delay() {
    // `u32::MAX` also proves the sum is not computed in 32 bits.
    for delay in [1, 86_400, u32::MAX] {
        let mollusk = mollusk();
        let result = Case::add_signer_call(&[], NEW_SIGNER, delay).run(&mollusk);
        assert_ok(&result);
        let active_at = CLOCK_TS + i64::from(delay);
        assert_signers(&result, &[(NEW_SIGNER, active_at)]);
        assert_eq!(
            take_events(&mollusk),
            vec![signer_added_event(NEW_SIGNER, active_at)]
        );
    }
}

#[test]
fn fills_last_free_slot() {
    let mut signers = active_signers(MAX_SIGNERS - 1);
    let result = Case::add_signer_call(&signers, NEW_SIGNER, 0).run(&mollusk());
    assert_ok(&result);
    signers.push((NEW_SIGNER, CLOCK_TS));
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
fn rejects_data_not_25_bytes() {
    let mut case = Case::valid();
    case.data.push(0);
    case.expect_err(PullVerifierError::InvalidInstructionDataLength);

    case = Case::valid();
    case.data.pop();
    case.expect_err(PullVerifierError::InvalidInstructionDataLength);
}

#[test]
fn rejects_zero_address_as_signer() {
    let case = Case::add_signer_call(&[], ZERO_EVM_ADDRESS, 0);
    case.expect_err(PullVerifierError::ZeroAddressNotAllowed);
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
fn rejects_adding_existing_signer() {
    // The last one is not yet active.
    let mut signers = active_signers(2);
    signers.push((NEW_SIGNER, CLOCK_TS + 1));
    for &(signer, _) in &signers {
        let case = Case::add_signer_call(&signers, signer, 0);
        case.expect_err(PullVerifierError::SignerAlreadyExists);
    }
}

#[test]
fn rejects_adding_when_all_slots_are_taken() {
    let case = Case::add_signer_call(&active_signers(MAX_SIGNERS), NEW_SIGNER, 0);
    case.expect_err(PullVerifierError::SignerCapacityFull);
}

#[test]
fn rejects_adding_existing_signer_even_when_all_slots_are_taken() {
    let signers = active_signers(MAX_SIGNERS);
    let case = Case::add_signer_call(&signers, signers[0].0, 0);
    case.expect_err(PullVerifierError::SignerAlreadyExists);
}
