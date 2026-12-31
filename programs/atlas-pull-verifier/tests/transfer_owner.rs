//! `transfer_owner` instruction tests (Mollusk).

mod setup;

use {
    atlas_pull_verifier_interface::{
        error::PullVerifierError,
        event,
        instruction::{SET_THRESHOLD, TRANSFER_OWNER},
        EVM_ADDRESS_LEN, MIN_THRESHOLD, ZERO_ADDRESS,
    },
    setup::*,
    solana_address::Address,
    solana_instruction::AccountMeta,
};

const NEW_OWNER: Address = Address::new_from_array([0x22; 32]);

// Account positions in `transfer_owner`.
const OWNER_INDEX: usize = 0;
const CONFIG_INDEX: usize = 1;

impl Case {
    /// A `transfer_owner` call signed by `signer` on a Config owned by `OWNER`.
    fn transfer_owner_call(signer: Address, new_owner: Address) -> Self {
        let mut data = vec![TRANSFER_OWNER];
        data.extend_from_slice(new_owner.as_ref());
        Self {
            data,
            metas: vec![
                AccountMeta::new_readonly(signer, true),
                AccountMeta::new(config_address(), false),
            ],
            accounts: vec![
                (signer, system_account(0)),
                (config_address(), config_account(OWNER, &[])),
            ],
        }
    }

    /// A valid call from `OWNER` to `NEW_OWNER`.
    fn valid() -> Self {
        Self::transfer_owner_call(OWNER, NEW_OWNER)
    }
}

/// Expected `OWNER_TRANSFERRED` event.
fn owner_transferred_event(old_owner: Address, new_owner: Address) -> Vec<u8> {
    let mut event = vec![event::OWNER_TRANSFERRED];
    event.extend_from_slice(old_owner.as_ref());
    event.extend_from_slice(new_owner.as_ref());
    event
}

#[test]
fn transfers_owner_and_keeps_signers() {
    // The last one is not yet active.
    let mut signers = active_signers(2);
    signers.push(([0xEE; EVM_ADDRESS_LEN], CLOCK_TS + 1));
    let mut case = Case::valid();
    case.accounts[CONFIG_INDEX].1 = config_account(OWNER, &signers);
    let mollusk = mollusk();
    let result = case.run(&mollusk);
    assert_ok(&result);
    // Only the Owner changes.
    assert_eq!(
        resulting_account(&result, &config_address()).data,
        config_account(NEW_OWNER, &signers).data
    );
    assert_eq!(
        take_events(&mollusk),
        vec![owner_transferred_event(OWNER, NEW_OWNER)]
    );
}

#[test]
fn only_new_owner_can_manage_config_after_transfer() {
    let mollusk = mollusk();
    let transferred = Case::valid().run(&mollusk);
    assert_ok(&transferred);
    let config = resulting_account(&transferred, &config_address());

    // `set_threshold` signed by `signer`.
    let set_threshold_call = |signer: Address| Case {
        data: vec![SET_THRESHOLD, MIN_THRESHOLD],
        metas: vec![
            AccountMeta::new_readonly(signer, true),
            AccountMeta::new(config_address(), false),
        ],
        accounts: vec![
            (signer, system_account(0)),
            (config_address(), config.clone()),
        ],
    };
    set_threshold_call(OWNER).expect_err(PullVerifierError::NotOwner);
    assert_ok(&set_threshold_call(NEW_OWNER).run(&mollusk));
}

#[test]
fn accepts_writable_owner() {
    // Writable when the Owner also pays the transaction fee.
    let mut case = Case::valid();
    case.metas[OWNER_INDEX].is_writable = true;
    assert_ok(&case.run(&mollusk()));
}

#[test]
fn rejects_data_not_33_bytes() {
    let mut case = Case::valid();
    case.data.push(0);
    case.expect_err(PullVerifierError::InvalidInstructionDataLength);

    case = Case::valid();
    case.data.pop();
    case.expect_err(PullVerifierError::InvalidInstructionDataLength);
}

#[test]
fn rejects_zero_address_as_new_owner() {
    let case = Case::transfer_owner_call(OWNER, Address::from(ZERO_ADDRESS));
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
    let case = Case::transfer_owner_call(Address::new_unique(), NEW_OWNER);
    case.expect_err(PullVerifierError::NotOwner);
}

#[test]
fn rejects_non_owner_even_when_new_owner_is_current_owner() {
    let case = Case::transfer_owner_call(Address::new_unique(), OWNER);
    case.expect_err(PullVerifierError::NotOwner);
}

#[test]
fn rejects_transfer_to_current_owner() {
    let case = Case::transfer_owner_call(OWNER, OWNER);
    case.expect_err(PullVerifierError::NewOwnerIsCurrentOwner);
}
