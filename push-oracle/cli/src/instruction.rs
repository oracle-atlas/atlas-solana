//! Instruction builders, following the layouts in the interface crate.

use {
    atlas_push_oracle_interface::{
        instruction::{CREATE_FEED, CREATE_FEED_MIN_LEN, INITIALIZE, SET_ROLE_LEN},
        seeds, FEED_ID_LEN,
    },
    solana_address::Address,
    solana_instruction::{AccountMeta, Instruction},
    solana_sdk_ids::{bpf_loader_upgradeable, system_program},
};

/// Config PDA of `program_id`.
pub fn config_address(program_id: &Address) -> Address {
    Address::find_program_address(&[seeds::CONFIG], program_id).0
}

/// Feed PDA of `feed_id`.
pub fn feed_address(program_id: &Address, feed_id: [u8; FEED_ID_LEN]) -> Address {
    Address::find_program_address(&[&feed_id], program_id).0
}

/// ProgramData account of `program_id`.
fn program_data_address(program_id: &Address) -> Address {
    Address::find_program_address(&[program_id.as_ref()], &bpf_loader_upgradeable::id()).0
}

/// `initialize` signed by the upgrade `authority`, which becomes the Owner.
pub fn initialize(program_id: &Address, authority: &Address) -> Instruction {
    Instruction::new_with_bytes(
        *program_id,
        &[INITIALIZE],
        vec![
            AccountMeta::new(*authority, true),
            AccountMeta::new(config_address(program_id), false),
            AccountMeta::new_readonly(*program_id, false),
            AccountMeta::new_readonly(program_data_address(program_id), false),
            AccountMeta::new_readonly(system_program::id(), false),
        ],
    )
}

/// `set_admin` or `set_reporter` (`tag`) signed by the `owner`, adding
/// `target` if `enabled`, else removing it.
pub fn set_role(
    program_id: &Address,
    tag: u8,
    owner: &Address,
    target: &Address,
    enabled: bool,
) -> Instruction {
    let mut data = Vec::with_capacity(SET_ROLE_LEN);
    data.push(tag);
    data.extend_from_slice(target.as_ref());
    data.push(enabled as u8);
    Instruction::new_with_bytes(
        *program_id,
        &data,
        vec![
            AccountMeta::new_readonly(*owner, true),
            AccountMeta::new(config_address(program_id), false),
        ],
    )
}

/// `create_feed` of `feed_id` signed by the `admin`, which pays the Feed rent.
pub fn create_feed(
    program_id: &Address,
    admin: &Address,
    feed_id: [u8; FEED_ID_LEN],
    decimals: u8,
    description: &[u8],
) -> Instruction {
    let mut data = Vec::with_capacity(CREATE_FEED_MIN_LEN + description.len());
    data.push(CREATE_FEED);
    data.extend_from_slice(&feed_id);
    data.push(decimals);
    data.push(description.len() as u8);
    data.extend_from_slice(description);
    Instruction::new_with_bytes(
        *program_id,
        &data,
        vec![
            AccountMeta::new(*admin, true),
            AccountMeta::new_readonly(config_address(program_id), false),
            AccountMeta::new(feed_address(program_id, feed_id), false),
            AccountMeta::new_readonly(system_program::id(), false),
        ],
    )
}
