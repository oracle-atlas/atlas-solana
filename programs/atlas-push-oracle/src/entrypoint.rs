//! Program entrypoint and instruction dispatch.

use {
    crate::{
        error::{custom, PushOracleError},
        processor::{self, set_role::Role},
    },
    atlas_push_oracle_interface::instruction,
    pinocchio::{
        no_allocator, nostd_panic_handler, program_entrypoint, AccountView, Address, ProgramResult,
    },
};

// Default capacity of 255 accounts: cheapest (no capacity checks). Its ~2 KB
// array shares this frame with inlined processors.
// On a frame overflow, mark the offending processor `#[inline(never)]`.
program_entrypoint!(process_instruction);
no_allocator!();
nostd_panic_handler!();

#[inline(always)]
fn process_instruction(
    program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    match data.first() {
        Some(&instruction::UPDATE_PRICES) => {
            processor::update_prices::process(program_id, accounts, data)
        }
        Some(&instruction::INITIALIZE) => {
            processor::initialize::process(program_id, accounts, data)
        }
        Some(&instruction::SET_ADMIN) => {
            processor::set_role::process(program_id, accounts, data, Role::Admin)
        }
        Some(&instruction::SET_REPORTER) => {
            processor::set_role::process(program_id, accounts, data, Role::Reporter)
        }
        Some(&instruction::TRANSFER_OWNER) => {
            processor::transfer_owner::process(program_id, accounts, data)
        }
        Some(&instruction::CREATE_FEED) => {
            processor::create_feed::process(program_id, accounts, data)
        }
        Some(&instruction::CLOSE_FEED) => {
            processor::close_feed::process(program_id, accounts, data)
        }
        _ => Err(custom(PushOracleError::InvalidInstruction)),
    }
}
