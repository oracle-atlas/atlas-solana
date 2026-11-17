//! Compute unit bench of every instruction on its success path, written to
//! `benches/compute_units.md`. Run with `just bench atlas-push-oracle`.

#[path = "../tests/setup/mod.rs"]
mod setup;

use {
    atlas_push_oracle_interface::{
        instruction::{
            CLOSE_FEED, CREATE_FEED, INITIALIZE, SET_ADMIN, SET_REPORTER, TRANSFER_OWNER,
            UPDATE_PRICES,
        },
        FEED_ID_LEN, MAX_REPORTERS,
    },
    mollusk_svm::program::{create_program_account_loader_v3, keyed_account_for_system_program},
    mollusk_svm_bencher::MolluskComputeUnitBencher,
    setup::*,
    solana_account::Account,
    solana_address::Address,
    solana_instruction::AccountMeta,
    solana_loader_v3_interface::state::UpgradeableLoaderState,
};

const OWNER: Address = Address::new_from_array([0x11; 32]);
const ADMIN: Address = Address::new_from_array([0x22; 32]);
const REPORTER: Address = Address::new_from_array([0x33; 32]);
const RECIPIENT: Address = Address::new_from_array([0x44; 32]);
/// Aggregated timestamp stored in the Feeds before `update_prices`.
const STORED_TS: u64 = CLOCK_TS - 60;
/// Largest `update_prices` batch in one v1 transaction.
const LARGEST_BATCH: usize = 60;

fn main() {
    let mollusk = mollusk();
    let clock = mollusk.sysvars.keyed_account_for_clock_sysvar();
    let rent = mollusk.sysvars.keyed_account_for_rent_sysvar();
    let cases = [
        ("initialize", initialize()),
        ("set_admin", set_role(SET_ADMIN)),
        ("set_reporter", set_role(SET_REPORTER)),
        ("transfer_owner", transfer_owner()),
        ("create_feed", create_feed()),
        ("update_prices_1", update_prices(1, &[REPORTER], &clock)),
        ("update_prices_10", update_prices(10, &[REPORTER], &clock)),
        (
            "update_prices_60",
            update_prices(LARGEST_BATCH, &[REPORTER], &clock),
        ),
        (
            "update_prices_1_last_reporter",
            update_prices(1, &reporters_with_signer_last(), &clock),
        ),
        (
            "update_prices_60_last_reporter",
            update_prices(LARGEST_BATCH, &reporters_with_signer_last(), &clock),
        ),
        ("close_feed", close_feed(&rent)),
    ];
    let instructions: Vec<_> = cases.iter().map(|(_, case)| case.instruction()).collect();
    let mut bencher = MolluskComputeUnitBencher::new(mollusk)
        .must_pass(true)
        .cpi_breakdown(true);
    for ((name, case), instruction) in cases.iter().zip(&instructions) {
        bencher = bencher.bench((name, instruction, case.accounts.as_slice()));
    }
    bencher.execute();
}

fn initialize() -> Case {
    let program_data_address = program_data_address();
    let mut program_data = vec![0; UpgradeableLoaderState::size_of_programdata_metadata()];
    let state = UpgradeableLoaderState::ProgramData {
        slot: 0,
        upgrade_authority_address: Some(OWNER),
    };
    bincode::serialize_into(&mut program_data[..], &state)
        .expect("Failed to serialize the ProgramData state");
    let (system_program_id, system_program_account) = keyed_account_for_system_program();
    Case {
        data: vec![INITIALIZE],
        metas: vec![
            AccountMeta::new(OWNER, true),
            AccountMeta::new(config_address(), false),
            AccountMeta::new_readonly(PROGRAM_ID, false),
            AccountMeta::new_readonly(program_data_address, false),
            AccountMeta::new_readonly(system_program_id, false),
        ],
        accounts: vec![
            (OWNER, system_account(RENT_EXEMPT_LAMPORTS)),
            (config_address(), Account::default()),
            (PROGRAM_ID, create_program_account_loader_v3(&PROGRAM_ID)),
            (
                program_data_address,
                Account {
                    lamports: RENT_EXEMPT_LAMPORTS,
                    data: program_data,
                    owner: solana_sdk_ids::bpf_loader_upgradeable::id(),
                    executable: false,
                    rent_epoch: 0,
                },
            ),
            (system_program_id, system_program_account),
        ],
    }
}

fn set_role(tag: u8) -> Case {
    let mut data = vec![tag];
    data.extend_from_slice(Address::new_unique().as_ref());
    data.push(1);
    Case {
        data,
        metas: vec![
            AccountMeta::new_readonly(OWNER, true),
            AccountMeta::new(config_address(), false),
        ],
        accounts: vec![
            (OWNER, system_account(0)),
            (config_address(), config_account(OWNER, &[], &[])),
        ],
    }
}

fn transfer_owner() -> Case {
    let mut data = vec![TRANSFER_OWNER];
    data.extend_from_slice(Address::new_unique().as_ref());
    Case {
        data,
        metas: vec![
            AccountMeta::new_readonly(OWNER, true),
            AccountMeta::new(config_address(), false),
        ],
        accounts: vec![
            (OWNER, system_account(0)),
            (config_address(), config_account(OWNER, &[], &[])),
        ],
    }
}

fn create_feed() -> Case {
    let feed_id = feed_id(0);
    let mut data = vec![CREATE_FEED];
    data.extend_from_slice(&feed_id);
    data.push(FEED_DECIMALS);
    data.push(FEED_DESCRIPTION.len() as u8);
    data.extend_from_slice(FEED_DESCRIPTION);
    let (system_program_id, system_program_account) = keyed_account_for_system_program();
    Case {
        data,
        metas: vec![
            AccountMeta::new(ADMIN, true),
            AccountMeta::new_readonly(config_address(), false),
            AccountMeta::new(feed_address(feed_id), false),
            AccountMeta::new_readonly(system_program_id, false),
        ],
        accounts: vec![
            (ADMIN, system_account(RENT_EXEMPT_LAMPORTS)),
            (config_address(), config_account(OWNER, &[ADMIN], &[])),
            (feed_address(feed_id), Account::default()),
            (system_program_id, system_program_account),
        ],
    }
}

fn update_prices(count: usize, reporters: &[Address], clock: &(Address, Account)) -> Case {
    let mut data = vec![UPDATE_PRICES, count as u8];
    let (clock_id, clock_account) = clock.clone();
    let mut metas = vec![
        AccountMeta::new_readonly(REPORTER, true),
        AccountMeta::new_readonly(config_address(), false),
        AccountMeta::new_readonly(clock_id, false),
    ];
    let mut accounts = vec![
        (REPORTER, system_account(0)),
        (config_address(), config_account(OWNER, &[], reporters)),
        (clock_id, clock_account),
    ];
    for index in 0..count {
        let feed_id = feed_id(index);
        data.extend_from_slice(&feed_id);
        data.extend_from_slice(&u48_bytes(CLOCK_TS));
        data.extend_from_slice(&FEED_PRICE.to_le_bytes());
        metas.push(AccountMeta::new(feed_address(feed_id), false));
        accounts.push((feed_address(feed_id), feed_account(feed_id, STORED_TS)));
    }
    Case {
        data,
        metas,
        accounts,
    }
}

fn close_feed(rent: &(Address, Account)) -> Case {
    let feed_id = feed_id(0);
    let mut data = vec![CLOSE_FEED];
    data.extend_from_slice(&feed_id);
    let (rent_id, rent_account) = rent.clone();
    Case {
        data,
        metas: vec![
            AccountMeta::new_readonly(OWNER, true),
            AccountMeta::new_readonly(config_address(), false),
            AccountMeta::new_readonly(rent_id, false),
            AccountMeta::new(feed_address(feed_id), false),
            AccountMeta::new(RECIPIENT, false),
        ],
        accounts: vec![
            (OWNER, system_account(0)),
            (config_address(), config_account(OWNER, &[], &[])),
            (rent_id, rent_account),
            (feed_address(feed_id), feed_account(feed_id, STORED_TS)),
            (RECIPIENT, system_account(RENT_EXEMPT_LAMPORTS)),
        ],
    }
}

fn feed_id(index: usize) -> [u8; FEED_ID_LEN] {
    (index as u32 + 1).to_be_bytes()
}

/// A full Reporter list with the signer in the last slot, the slowest to find.
fn reporters_with_signer_last() -> Vec<Address> {
    let mut reporters: Vec<Address> = (1..MAX_REPORTERS).map(|_| Address::new_unique()).collect();
    reporters.push(REPORTER);
    reporters
}
