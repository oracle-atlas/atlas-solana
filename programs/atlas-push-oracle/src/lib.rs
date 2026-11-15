//! Atlas Push Oracle on-chain program.
//!
//! SBF-only: compiles to an empty crate on host targets.
#![cfg(target_os = "solana")]
#![no_std]

mod accounts;
mod entrypoint;
mod error;
mod event;
mod processor;
