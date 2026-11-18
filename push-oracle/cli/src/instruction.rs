//! Instruction builders, following the layouts in the interface crate.

use {
    crate::PROGRAM_ID,
    atlas_push_oracle_interface::{
        instruction::{CREATE_FEED, CREATE_FEED_MIN_LEN, INITIALIZE, SET_ROLE_LEN},
        seeds,
    },
    atlas_push_oracle_sdk::{feed_address, FeedId},
    solana_address::Address,
    solana_instruction::{AccountMeta, Instruction},
    solana_sdk_ids::{bpf_loader_upgradeable, system_program},
};

/// Config PDA.
pub fn config_address() -> Address {
    Address::find_program_address(&[seeds::CONFIG], &PROGRAM_ID).0
}

/// ProgramData account of the program.
fn program_data_address() -> Address {
    Address::find_program_address(&[PROGRAM_ID.as_ref()], &bpf_loader_upgradeable::id()).0
}

/// `initialize` signed by the upgrade `authority`, which becomes the Owner.
pub fn initialize(authority: &Address) -> Instruction {
    Instruction::new_with_bytes(
        PROGRAM_ID,
        &[INITIALIZE],
        vec![
            AccountMeta::new(*authority, true),
            AccountMeta::new(config_address(), false),
            AccountMeta::new_readonly(PROGRAM_ID, false),
            AccountMeta::new_readonly(program_data_address(), false),
            AccountMeta::new_readonly(system_program::id(), false),
        ],
    )
}

/// `set_admin` or `set_reporter` (`tag`) signed by the `owner`, adding
/// `target` if `enabled`, else removing it.
pub fn set_role(tag: u8, owner: &Address, target: &Address, enabled: bool) -> Instruction {
    let mut data = Vec::with_capacity(SET_ROLE_LEN);
    data.push(tag);
    data.extend_from_slice(target.as_ref());
    data.push(enabled as u8);
    Instruction::new_with_bytes(
        PROGRAM_ID,
        &data,
        vec![
            AccountMeta::new_readonly(*owner, true),
            AccountMeta::new(config_address(), false),
        ],
    )
}

/// `create_feed` of `feed_id` signed by the `admin`, which pays the Feed rent.
pub fn create_feed(
    admin: &Address,
    feed_id: FeedId,
    decimals: u8,
    description: &[u8],
) -> Instruction {
    let mut data = Vec::with_capacity(CREATE_FEED_MIN_LEN + description.len());
    data.push(CREATE_FEED);
    data.extend_from_slice(&feed_id.to_bytes());
    data.push(decimals);
    data.push(description.len() as u8);
    data.extend_from_slice(description);
    Instruction::new_with_bytes(
        PROGRAM_ID,
        &data,
        vec![
            AccountMeta::new(*admin, true),
            AccountMeta::new_readonly(config_address(), false),
            AccountMeta::new(feed_address(feed_id), false),
            AccountMeta::new_readonly(system_program::id(), false),
        ],
    )
}
