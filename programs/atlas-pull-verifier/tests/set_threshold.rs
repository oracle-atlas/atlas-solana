//! `set_threshold` instruction tests (Mollusk).

mod setup;

use {
    atlas_pull_verifier_interface::{
        error::PullVerifierError,
        event,
        instruction::SET_THRESHOLD,
        state::{Config, Pod},
        INITIAL_THRESHOLD, MAX_THRESHOLD, MIN_THRESHOLD,
    },
    setup::*,
    solana_account::Account,
    solana_address::Address,
    solana_instruction::AccountMeta,
};

// Account positions in `set_threshold`.
const OWNER_INDEX: usize = 0;
const CONFIG_INDEX: usize = 1;

impl Case {
    /// A `set_threshold` call on a Config that has `current_threshold`.
    fn set_threshold_call(current_threshold: u8, new_threshold: u8) -> Self {
        Self {
            data: vec![SET_THRESHOLD, new_threshold],
            metas: vec![
                AccountMeta::new_readonly(OWNER, true),
                AccountMeta::new(config_address(), false),
            ],
            accounts: vec![
                (OWNER, system_account(0)),
                (
                    config_address(),
                    config_account_with_threshold(current_threshold),
                ),
            ],
        }
    }

    /// A valid call that lowers the threshold to the minimum.
    fn valid() -> Self {
        Self::set_threshold_call(INITIAL_THRESHOLD, MIN_THRESHOLD)
    }
}

/// Config account with three signers and the given threshold.
fn config_account_with_threshold(threshold: u8) -> Account {
    let mut account = config_account(OWNER, &active_signers(3));
    Config::from_bytes_mut(&mut account.data)
        .expect("Failed to view Config data, wrong length")
        .threshold = threshold;
    account
}

/// Expected `THRESHOLD_SET` event.
fn threshold_set_event(old_threshold: u8, new_threshold: u8) -> Vec<u8> {
    vec![event::THRESHOLD_SET, old_threshold, new_threshold]
}

#[test]
fn sets_threshold() {
    // The last ones exceed the three signers in Config, which is allowed.
    for (old, new) in [
        (INITIAL_THRESHOLD, MIN_THRESHOLD),
        (MIN_THRESHOLD, INITIAL_THRESHOLD),
        (INITIAL_THRESHOLD, INITIAL_THRESHOLD + 1),
        (INITIAL_THRESHOLD, MAX_THRESHOLD),
    ] {
        let mollusk = mollusk();
        let result = Case::set_threshold_call(old, new).run(&mollusk);
        assert_ok(&result);
        // Only the threshold changes.
        assert_eq!(
            resulting_account(&result, &config_address()).data,
            config_account_with_threshold(new).data
        );
        assert_eq!(take_events(&mollusk), vec![threshold_set_event(old, new)]);
    }
}

#[test]
fn accepts_writable_owner() {
    // Writable when the Owner also pays the transaction fee.
    let mut case = Case::valid();
    case.metas[OWNER_INDEX].is_writable = true;
    assert_ok(&case.run(&mollusk()));
}

#[test]
fn rejects_data_not_2_bytes() {
    let mut case = Case::valid();
    case.data.push(0);
    case.expect_err(PullVerifierError::InvalidInstructionDataLength);

    case = Case::valid();
    case.data.pop();
    case.expect_err(PullVerifierError::InvalidInstructionDataLength);
}

#[test]
fn rejects_threshold_out_of_range() {
    for threshold in [0, 11, u8::MAX] {
        let case = Case::set_threshold_call(INITIAL_THRESHOLD, threshold);
        case.expect_err(PullVerifierError::ThresholdOutOfRange);
    }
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
fn rejects_new_threshold_that_is_current_threshold() {
    let case = Case::set_threshold_call(INITIAL_THRESHOLD, INITIAL_THRESHOLD);
    case.expect_err(PullVerifierError::NewThresholdIsCurrentThreshold);
}
