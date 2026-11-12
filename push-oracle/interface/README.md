# atlas-push-oracle-interface

Protocol definitions for the **Atlas Push Oracle** Solana program: account
discriminators, account layouts (field offsets and lengths), PDA seeds,
instruction and event encodings.

This crate contains no logic and has no dependencies (`no_std`). It is the
single source of truth shared by the on-chain program and
[`atlas-push-oracle-sdk`](https://crates.io/crates/atlas-push-oracle-sdk).
Most integrators should depend on the SDK instead of this crate directly.

> Pre-release (0.0.x). The protocol is not yet deployed and may change.

License: MIT
