//! Program entrypoint and instruction dispatch.

use {
    crate::{
        error::{custom, PushOracleError},
        processor,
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
    // TODO: add the batch price update (the hot path) as the first arm.
    match data.first() {
        Some(&instruction::INITIALIZE) => {
            processor::initialize::process(program_id, accounts, data)
        }
        _ => Err(custom(PushOracleError::InvalidInstruction)),
    }
}
