//! `transfer_owner` instruction tests (Mollusk).

mod setup;

use {
    atlas_push_oracle_interface::{
        error::PushOracleError,
        event::OWNER_TRANSFERRED,
        instruction::{SET_ADMIN, TRANSFER_OWNER},
        ZERO_ADDRESS,
    },
    setup::*,
    solana_address::Address,
    solana_instruction::AccountMeta,
};

const OWNER: Address = Address::new_from_array([0x11; 32]);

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
                (config_address(), config_account(OWNER, &[], &[])),
            ],
        }
    }

    /// A valid call from `OWNER` to a new address.
    fn valid_transfer() -> Self {
        Self::transfer_owner_call(OWNER, Address::new_unique())
    }
}

/// Expected `OWNER_TRANSFERRED` event.
fn expected_event(old_owner: Address, new_owner: Address) -> Vec<u8> {
    let mut event = vec![OWNER_TRANSFERRED];
    event.extend_from_slice(old_owner.as_ref());
    event.extend_from_slice(new_owner.as_ref());
    event
}

#[test]
fn transfers_owner_and_keeps_roles() {
    let [admin, reporter, new_owner] = [
        Address::new_unique(),
        Address::new_unique(),
        Address::new_unique(),
    ];
    let mut case = Case::transfer_owner_call(OWNER, new_owner);
    case.accounts[CONFIG_INDEX].1 = config_account(OWNER, &[admin], &[reporter]);
    let mollusk = mollusk();
    let result = case.run(&mollusk);
    assert_ok(&result);

    let config = resulting_account(&result, &config_address());
    let state = config_state(&config);
    assert_eq!(state.owner, new_owner.to_bytes());
    assert_eq!(state.admin_count, 1);
    assert_eq!(state.admins[0], admin.to_bytes());
    assert_eq!(state.reporter_count, 1);
    assert_eq!(state.reporters[0], reporter.to_bytes());

    assert_eq!(
        take_events(&mollusk),
        vec![expected_event(OWNER, new_owner)]
    );
    println!("transfer_owner CU: {}", result.compute_units_consumed);
}

#[test]
fn only_new_owner_can_manage_roles_after_transfer() {
    let new_owner = Address::new_unique();
    let mollusk = mollusk();
    let transferred = Case::transfer_owner_call(OWNER, new_owner).run(&mollusk);
    assert_ok(&transferred);
    let config = resulting_account(&transferred, &config_address());

    // `set_admin` adding a new admin, signed by `signer`.
    let set_admin_call = |signer: Address| {
        let mut data = vec![SET_ADMIN];
        data.extend_from_slice(Address::new_unique().as_ref());
        data.push(1);
        Case {
            data,
            metas: vec![
                AccountMeta::new_readonly(signer, true),
                AccountMeta::new(config_address(), false),
            ],
            accounts: vec![
                (signer, system_account(0)),
                (config_address(), config.clone()),
            ],
        }
    };
    set_admin_call(OWNER).expect_err(PushOracleError::NotOwner);
    assert_ok(&set_admin_call(new_owner).run(&mollusk));
}

#[test]
fn accepts_writable_owner() {
    // Writable when the Owner also pays the transaction fee.
    let mut case = Case::valid_transfer();
    case.metas[OWNER_INDEX].is_writable = true;
    assert_ok(&case.run(&mollusk()));
}

#[test]
fn rejects_data_not_33_bytes() {
    let mut case = Case::valid_transfer();
    case.data.push(0);
    case.expect_err(PushOracleError::InvalidInstructionDataLength);

    case = Case::valid_transfer();
    case.data.pop();
    case.expect_err(PushOracleError::InvalidInstructionDataLength);
}

#[test]
fn rejects_zero_address_as_new_owner() {
    let case = Case::transfer_owner_call(OWNER, Address::from(ZERO_ADDRESS));
    case.expect_err(PushOracleError::ZeroAddressNotAllowed);
}

#[test]
fn rejects_fewer_than_two_accounts() {
    let mut case = Case::valid_transfer();
    case.metas.pop();
    case.accounts.pop();
    case.expect_err(PushOracleError::InvalidAccountCount);
}

#[test]
fn rejects_more_than_two_accounts() {
    let mut case = Case::valid_transfer();
    let extra = Address::new_unique();
    case.metas.push(AccountMeta::new_readonly(extra, false));
    case.accounts.push((extra, system_account(1)));
    case.expect_err(PushOracleError::InvalidAccountCount);
}

#[test]
fn rejects_owner_that_did_not_sign() {
    let mut case = Case::valid_transfer();
    case.metas[OWNER_INDEX].is_signer = false;
    case.expect_err(PushOracleError::MissingSignature);
}

#[test]
fn rejects_readonly_config_account() {
    let mut case = Case::valid_transfer();
    case.metas[CONFIG_INDEX].is_writable = false;
    case.expect_err(PushOracleError::AccountNotWritable);
}

#[test]
fn rejects_config_not_owned_by_program() {
    let mut case = Case::valid_transfer();
    case.accounts[CONFIG_INDEX].1.owner = solana_sdk_ids::system_program::id();
    case.expect_err(PushOracleError::InvalidConfigAccount);
}

#[test]
fn rejects_config_with_wrong_data_length() {
    let mut case = Case::valid_transfer();
    case.accounts[CONFIG_INDEX].1.data.push(0);
    case.expect_err(PushOracleError::InvalidConfigAccount);
}

#[test]
fn rejects_config_with_wrong_discriminator() {
    let mut case = Case::valid_transfer();
    case.accounts[CONFIG_INDEX].1.data[0] = 0;
    case.expect_err(PushOracleError::InvalidConfigAccount);
}

#[test]
fn rejects_signer_that_is_not_config_owner() {
    let case = Case::transfer_owner_call(Address::new_unique(), Address::new_unique());
    case.expect_err(PushOracleError::NotOwner);
}

#[test]
fn rejects_non_owner_even_when_new_owner_is_current_owner() {
    let case = Case::transfer_owner_call(Address::new_unique(), OWNER);
    case.expect_err(PushOracleError::NotOwner);
}

#[test]
fn rejects_transfer_to_current_owner() {
    let case = Case::transfer_owner_call(OWNER, OWNER);
    case.expect_err(PushOracleError::NewOwnerIsCurrentOwner);
}
