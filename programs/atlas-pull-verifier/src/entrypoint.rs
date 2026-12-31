//! Program entrypoint and instruction dispatch.

use {
    crate::{
        error::{custom, PullVerifierError},
        processor,
    },
    atlas_pull_verifier_interface::instruction,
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
        Some(&instruction::INITIALIZE) => {
            processor::initialize::process(program_id, accounts, data)
        }
        Some(&instruction::ADD_SIGNER) => {
            processor::add_signer::process(program_id, accounts, data)
        }
        Some(&instruction::REMOVE_SIGNER) => {
            processor::remove_signer::process(program_id, accounts, data)
        }
        Some(&instruction::TRANSFER_OWNER) => {
            processor::transfer_owner::process(program_id, accounts, data)
        }
        Some(&instruction::SET_THRESHOLD) => {
            processor::set_threshold::process(program_id, accounts, data)
        }
        Some(&instruction::SET_PAUSED) => {
            processor::set_paused::process(program_id, accounts, data)
        }
        _ => Err(custom(PullVerifierError::InvalidInstruction)),
    }
}
