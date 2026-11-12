# atlas-push-oracle-anchor

Anchor adapter for **Atlas Push Oracle** price feeds on Solana, built on top of
[`atlas-push-oracle-sdk`](https://crates.io/crates/atlas-push-oracle-sdk).
It will provide an `Account<'info, FeedAccount>`-style integration that checks
account ownership and the 1-byte discriminator.

> Pre-release placeholder (0.0.x). The Anchor integration is not implemented
> yet; this version only re-exports the base SDK.

License: MIT
