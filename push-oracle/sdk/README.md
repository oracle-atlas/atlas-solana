# atlas-push-oracle-sdk

Framework-agnostic Rust SDK for consuming **Atlas Push Oracle** price feeds on
Solana. Works with Pinocchio, native `solana-program` and off-chain code; it
operates on raw account data, owner bytes and program ID so it does not pin any
Solana crate version. An Anchor adapter is provided by
[`atlas-push-oracle-anchor`](https://crates.io/crates/atlas-push-oracle-anchor).

Consumers read feed accounts directly; no CPI is required.

```rust,ignore
let feed = atlas_push_oracle_sdk::read_feed(data, &owner, &program_id, &feed_id)?;
let (price, decimals) = feed.price_no_older_than(now_unix, max_age_secs)?;
// real price = price / 10^decimals
```

> Pre-release (0.0.x). The protocol is not yet deployed and the API may change.

License: MIT
