//! Atlas Push Oracle Solana program.
//!
//! Instruction handlers are not implemented yet; every instruction currently
//! fails.
#![cfg_attr(target_os = "solana", no_std)]

use atlas_push_oracle_interface::instruction;
use pinocchio::{error::ProgramError, AccountView, Address, ProgramResult};

#[cfg(target_os = "solana")]
mod entry {
    pinocchio::program_entrypoint!(super::process_instruction);
    pinocchio::no_allocator!();
    pinocchio::nostd_panic_handler!();
}

/// Program instruction dispatcher.
pub fn process_instruction(
    _program_id: &Address,
    _accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    match data.first() {
        Some(&instruction::UPDATE_PRICES)
        | Some(&instruction::INITIALIZE)
        | Some(&instruction::SET_ADMIN)
        | Some(&instruction::SET_REPORTER)
        | Some(&instruction::TRANSFER_OWNER)
        | Some(&instruction::CREATE_FEED)
        | Some(&instruction::CLOSE_FEED) => Err(ProgramError::Custom(0)), // TODO: implement
        _ => Err(ProgramError::InvalidInstructionData),
    }
}
