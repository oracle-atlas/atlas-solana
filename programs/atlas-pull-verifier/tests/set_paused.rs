//! `set_paused` instruction tests (Mollusk).

mod setup;

use {
    atlas_pull_verifier_interface::{
        error::PullVerifierError,
        event,
        instruction::{ADD_SIGNER, REMOVE_SIGNER, SET_PAUSED, SET_THRESHOLD, TRANSFER_OWNER},
        state::{Config, Pod},
        EVM_ADDRESS_LEN, MIN_THRESHOLD,
    },
    setup::*,
    solana_account::Account,
    solana_address::Address,
    solana_instruction::AccountMeta,
};

// Account positions in `set_paused`.
const OWNER_INDEX: usize = 0;
const CONFIG_INDEX: usize = 1;

impl Case {
    /// A `set_paused` call on a Config that has `current_paused`.
    fn set_paused_call(current_paused: u8, new_paused: u8) -> Self {
        Self {
            data: vec![SET_PAUSED, new_paused],
            metas: vec![
                AccountMeta::new_readonly(OWNER, true),
                AccountMeta::new(config_address(), false),
            ],
            accounts: vec![
                (OWNER, system_account(0)),
                (config_address(), config_account_with_paused(current_paused)),
            ],
        }
    }

    /// A valid call that pauses verification.
    fn valid() -> Self {
        Self::set_paused_call(0, 1)
    }
}

/// Config account with three signers and the given `paused` flag.
fn config_account_with_paused(paused: u8) -> Account {
    let mut account = config_account(OWNER, &active_signers(3));
    Config::from_bytes_mut(&mut account.data)
        .expect("Failed to view Config data, wrong length")
        .paused = paused;
    account
}

/// Expected `PAUSED_SET` event.
fn paused_set_event(paused: u8) -> Vec<u8> {
    vec![event::PAUSED_SET, paused]
}

#[test]
fn pauses_and_resumes() {
    for (old, new) in [(0, 1), (1, 0)] {
        let mollusk = mollusk();
        let result = Case::set_paused_call(old, new).run(&mollusk);
        assert_ok(&result);
        // Only `paused` changes.
        assert_eq!(
            resulting_account(&result, &config_address()).data,
            config_account_with_paused(new).data
        );
        assert_eq!(take_events(&mollusk), vec![paused_set_event(new)]);
    }
}

#[test]
fn other_management_instructions_work_while_paused() {
    let mut add_signer = vec![ADD_SIGNER];
    add_signer.extend_from_slice(&[0xEE; EVM_ADDRESS_LEN]);
    add_signer.extend_from_slice(&0u32.to_le_bytes());
    let mut remove_signer = vec![REMOVE_SIGNER];
    remove_signer.extend_from_slice(&active_signers(1)[0].0);
    let mut transfer_owner = vec![TRANSFER_OWNER];
    transfer_owner.extend_from_slice(Address::new_unique().as_ref());
    let set_threshold = vec![SET_THRESHOLD, MIN_THRESHOLD];

    for data in [add_signer, remove_signer, transfer_owner, set_threshold] {
        // All of them take the same accounts as `set_paused`.
        let mut case = Case::set_paused_call(1, 0);
        case.data = data;
        let result = case.run(&mollusk());
        assert_ok(&result);
        let config = resulting_account(&result, &config_address());
        assert_eq!(config_state(&config).paused, 1);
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
fn rejects_paused_flag_not_0_or_1() {
    for paused in [2, u8::MAX] {
        let case = Case::set_paused_call(0, paused);
        case.expect_err(PullVerifierError::InvalidPausedFlag);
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
fn rejects_new_paused_that_is_current_paused() {
    for paused in [0, 1] {
        let case = Case::set_paused_call(paused, paused);
        case.expect_err(PullVerifierError::NewPausedIsCurrentPaused);
    }
}
