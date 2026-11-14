//! `set_admin` and `set_reporter` instruction tests (Mollusk).

mod setup;

use {
    atlas_push_oracle_interface::{
        error::PushOracleError,
        event,
        instruction::{SET_ADMIN, SET_REPORTER},
        state::Config,
        ADDRESS_LEN, MAX_ADMINS, MAX_REPORTERS, ZERO_ADDRESS,
    },
    mollusk_svm::result::InstructionResult,
    setup::*,
    solana_account::Account,
    solana_address::Address,
    solana_instruction::AccountMeta,
};

const OWNER: Address = Address::new_from_array([0x11; 32]);

// Account positions in `set_admin` and `set_reporter`.
const OWNER_INDEX: usize = 0;
const CONFIG_INDEX: usize = 1;

#[derive(Clone, Copy, Debug)]
enum Role {
    Admin,
    Reporter,
}

impl Role {
    const ALL: [Role; 2] = [Role::Admin, Role::Reporter];

    fn instruction_tag(self) -> u8 {
        match self {
            Role::Admin => SET_ADMIN,
            Role::Reporter => SET_REPORTER,
        }
    }

    fn event_tag(self) -> u8 {
        match self {
            Role::Admin => event::ADMIN_SET,
            Role::Reporter => event::REPORTER_SET,
        }
    }

    fn max_holders(self) -> usize {
        match self {
            Role::Admin => MAX_ADMINS,
            Role::Reporter => MAX_REPORTERS,
        }
    }

    /// Config account where this role has `holders` and the other role has none.
    fn config_account_with_holders(self, holders: &[Address]) -> Account {
        match self {
            Role::Admin => config_account(OWNER, holders, &[]),
            Role::Reporter => config_account(OWNER, &[], holders),
        }
    }

    /// Holder count and all slots of this role.
    fn holder_count_and_slots(self, config: &Config) -> (u8, &[[u8; ADDRESS_LEN]]) {
        match self {
            Role::Admin => (config.admin_count, &config.admins),
            Role::Reporter => (config.reporter_count, &config.reporters),
        }
    }

    /// Expected `ADMIN_SET` or `REPORTER_SET` event.
    fn expected_event(self, target: Address, enabled: u8) -> Vec<u8> {
        let mut event = vec![self.event_tag()];
        event.extend_from_slice(target.as_ref());
        event.push(enabled);
        event
    }

    /// The other role.
    fn other_role(self) -> Role {
        match self {
            Role::Admin => Role::Reporter,
            Role::Reporter => Role::Admin,
        }
    }
}

impl Case {
    /// A `set_admin` or `set_reporter` call on a Config where `role` has `holders`.
    fn set_role_call(role: Role, holders: &[Address], target: Address, enabled: u8) -> Self {
        let mut data = vec![role.instruction_tag()];
        data.extend_from_slice(target.as_ref());
        data.push(enabled);
        Self {
            data,
            metas: vec![
                AccountMeta::new_readonly(OWNER, true),
                AccountMeta::new(config_address(), false),
            ],
            accounts: vec![
                (OWNER, system_account(0)),
                (config_address(), role.config_account_with_holders(holders)),
            ],
        }
    }

    /// A valid call that adds a new holder to an empty role.
    fn valid_add_to_empty(role: Role) -> Self {
        Self::set_role_call(role, &[], Address::new_unique(), 1)
    }
}

/// `count` distinct new addresses.
fn unique_addresses(count: usize) -> Vec<Address> {
    (0..count).map(|_| Address::new_unique()).collect()
}

/// Asserts `role` holds exactly `expected`, in order, with the remaining slots zeroed.
fn assert_role_holders(result: &InstructionResult, role: Role, expected: &[Address]) {
    let config = resulting_account(result, &config_address());
    let (count, slots) = role.holder_count_and_slots(config_state(&config));
    assert_eq!(count as usize, expected.len(), "{role:?} count");
    for (slot, holder) in slots.iter().zip(expected) {
        assert_eq!(slot, &holder.to_bytes(), "{role:?} holder");
    }
    assert!(
        slots[expected.len()..]
            .iter()
            .all(|slot| slot == &ZERO_ADDRESS),
        "{role:?} unused slots are not zeroed"
    );
}

#[test]
fn adds_new_holder_to_empty_role() {
    for role in Role::ALL {
        let target = Address::new_unique();
        let mollusk = mollusk();
        let result = Case::set_role_call(role, &[], target, 1).run(&mollusk);
        assert_ok(&result);
        assert_role_holders(&result, role, &[target]);
        assert_role_holders(&result, role.other_role(), &[]);

        assert_eq!(take_events(&mollusk), vec![role.expected_event(target, 1)]);
        println!("{role:?} add CU: {}", result.compute_units_consumed);
    }
}

#[test]
fn fills_last_free_slot() {
    for role in Role::ALL {
        let mut holders = unique_addresses(role.max_holders() - 1);
        let target = Address::new_unique();
        let result = Case::set_role_call(role, &holders, target, 1).run(&mollusk());
        assert_ok(&result);
        holders.push(target);
        assert_role_holders(&result, role, &holders);
    }
}

#[test]
fn removes_holder_by_moving_last_holder_into_its_slot() {
    for role in Role::ALL {
        let [a, b, c] = [
            Address::new_unique(),
            Address::new_unique(),
            Address::new_unique(),
        ];
        let mollusk = mollusk();
        let result = Case::set_role_call(role, &[a, b, c], a, 0).run(&mollusk);
        assert_ok(&result);
        assert_role_holders(&result, role, &[c, b]);

        assert_eq!(take_events(&mollusk), vec![role.expected_event(a, 0)]);
        println!("{role:?} remove CU: {}", result.compute_units_consumed);
    }
}

#[test]
fn removes_holder_in_last_used_slot() {
    for role in Role::ALL {
        let [a, b] = [Address::new_unique(), Address::new_unique()];
        let result = Case::set_role_call(role, &[a, b], b, 0).run(&mollusk());
        assert_ok(&result);
        assert_role_holders(&result, role, &[a]);
    }
}

#[test]
fn removes_only_holder_leaving_role_empty() {
    for role in Role::ALL {
        let a = Address::new_unique();
        let result = Case::set_role_call(role, &[a], a, 0).run(&mollusk());
        assert_ok(&result);
        assert_role_holders(&result, role, &[]);
    }
}

#[test]
fn adds_address_that_already_holds_other_role() {
    for role in Role::ALL {
        let a = Address::new_unique();
        let mut case = Case::set_role_call(role, &[], a, 1);
        case.accounts[CONFIG_INDEX].1 = role.other_role().config_account_with_holders(&[a]);
        let result = case.run(&mollusk());
        assert_ok(&result);
        assert_role_holders(&result, role, &[a]);
        assert_role_holders(&result, role.other_role(), &[a]);
    }
}

#[test]
fn accepts_writable_owner() {
    // Writable when the Owner also pays the transaction fee.
    for role in Role::ALL {
        let mut case = Case::valid_add_to_empty(role);
        case.metas[OWNER_INDEX].is_writable = true;
        assert_ok(&case.run(&mollusk()));
    }
}

#[test]
fn rejects_data_not_34_bytes() {
    for role in Role::ALL {
        let mut case = Case::valid_add_to_empty(role);
        case.data.push(0);
        case.expect_err(PushOracleError::InvalidInstructionDataLength);

        case = Case::valid_add_to_empty(role);
        case.data.pop();
        case.expect_err(PushOracleError::InvalidInstructionDataLength);
    }
}

#[test]
fn rejects_enabled_flag_other_than_0_or_1() {
    for role in Role::ALL {
        let case = Case::set_role_call(role, &[], Address::new_unique(), 2);
        case.expect_err(PushOracleError::InvalidEnabledFlag);
    }
}

#[test]
fn rejects_zero_address_as_target() {
    for role in Role::ALL {
        for enabled in [0, 1] {
            let case = Case::set_role_call(role, &[], Address::from(ZERO_ADDRESS), enabled);
            case.expect_err(PushOracleError::ZeroAddressNotAllowed);
        }
    }
}

#[test]
fn rejects_fewer_than_two_accounts() {
    for role in Role::ALL {
        let mut case = Case::valid_add_to_empty(role);
        case.metas.pop();
        case.accounts.pop();
        case.expect_err(PushOracleError::InvalidAccountCount);
    }
}

#[test]
fn rejects_more_than_two_accounts() {
    for role in Role::ALL {
        let mut case = Case::valid_add_to_empty(role);
        let extra = Address::new_unique();
        case.metas.push(AccountMeta::new_readonly(extra, false));
        case.accounts.push((extra, system_account(1)));
        case.expect_err(PushOracleError::InvalidAccountCount);
    }
}

#[test]
fn rejects_owner_that_did_not_sign() {
    for role in Role::ALL {
        let mut case = Case::valid_add_to_empty(role);
        case.metas[OWNER_INDEX].is_signer = false;
        case.expect_err(PushOracleError::MissingSignature);
    }
}

#[test]
fn rejects_readonly_config_account() {
    for role in Role::ALL {
        let mut case = Case::valid_add_to_empty(role);
        case.metas[CONFIG_INDEX].is_writable = false;
        case.expect_err(PushOracleError::AccountNotWritable);
    }
}

#[test]
fn rejects_config_not_owned_by_program() {
    for role in Role::ALL {
        let mut case = Case::valid_add_to_empty(role);
        case.accounts[CONFIG_INDEX].1.owner = solana_sdk_ids::system_program::id();
        case.expect_err(PushOracleError::InvalidConfigAccount);
    }
}

#[test]
fn rejects_config_with_wrong_data_length() {
    for role in Role::ALL {
        let mut case = Case::valid_add_to_empty(role);
        case.accounts[CONFIG_INDEX].1.data.push(0);
        case.expect_err(PushOracleError::InvalidConfigAccount);
    }
}

#[test]
fn rejects_config_with_wrong_discriminator() {
    for role in Role::ALL {
        let mut case = Case::valid_add_to_empty(role);
        case.accounts[CONFIG_INDEX].1.data[0] = 0;
        case.expect_err(PushOracleError::InvalidConfigAccount);
    }
}

#[test]
fn rejects_signer_that_is_not_config_owner() {
    for role in Role::ALL {
        let mut case = Case::valid_add_to_empty(role);
        case.replace(OWNER_INDEX, Address::new_unique(), system_account(0));
        case.expect_err(PushOracleError::NotOwner);
    }
}

#[test]
fn rejects_adding_address_that_already_holds_role() {
    for role in Role::ALL {
        let a = Address::new_unique();
        let case = Case::set_role_call(role, &[Address::new_unique(), a], a, 1);
        case.expect_err(PushOracleError::RoleAlreadyAssigned);
    }
}

#[test]
fn rejects_adding_when_all_slots_are_taken() {
    for role in Role::ALL {
        let holders = unique_addresses(role.max_holders());
        let case = Case::set_role_call(role, &holders, Address::new_unique(), 1);
        case.expect_err(PushOracleError::RoleCapacityFull);
    }
}

#[test]
fn rejects_adding_existing_holder_even_when_all_slots_are_taken() {
    for role in Role::ALL {
        let holders = unique_addresses(role.max_holders());
        let case = Case::set_role_call(role, &holders, holders[0], 1);
        case.expect_err(PushOracleError::RoleAlreadyAssigned);
    }
}

#[test]
fn rejects_removing_address_that_does_not_hold_role() {
    for role in Role::ALL {
        let case = Case::set_role_call(role, &[Address::new_unique()], Address::new_unique(), 0);
        case.expect_err(PushOracleError::RoleNotFound);

        let case = Case::set_role_call(role, &[], Address::new_unique(), 0);
        case.expect_err(PushOracleError::RoleNotFound);
    }
}
