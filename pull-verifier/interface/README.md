# atlas-pull-verifier-interface

Protocol definitions for the **Atlas Pull Verifier** Solana program: account
discriminators, account layouts (field offsets and lengths), PDA seeds,
instruction and event encodings, and error codes.

This crate contains no logic and has no dependencies (`no_std`). It is the
single source of truth shared by the on-chain program and
[`atlas-pull-verifier-sdk`](https://crates.io/crates/atlas-pull-verifier-sdk).
Most integrators should depend on the SDK instead of this crate directly.

> Pre-release (0.0.x). The program is in development, so this crate is
> incomplete and may change.

License: MIT
