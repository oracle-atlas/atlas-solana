# atlas-pull-verifier-sdk

Rust SDK for consuming **Atlas Pull Verifier** price payloads on Solana. It verifies a signed payload by CPI into the Atlas Pull Verifier program (checking the verifier program ID), then decodes the same payload into price data. CPI helpers will be provided for Pinocchio and native `solana-program` behind features; off-chain decoding needs neither.

> Pre-release placeholder (0.0.x). The Atlas Pull Verifier is under design and
> this crate does not contain a usable API yet.

License: MIT
