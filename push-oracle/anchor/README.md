# atlas-push-oracle-anchor

Anchor 1.x adapter for reading **Atlas Push Oracle** price feeds on Solana,
built on [`atlas-push-oracle-sdk`](../sdk).

It provides `AtlasFeed`, an account type for `Account<'info, AtlasFeed>`.
Anchor checks the Feed account while loading the accounts struct, and every
read of its price takes the expected feed ID. The adapter re-exports `FeedId`,
`FeedPrice`, `SdkError` and `PROGRAM_ID`, so programs do not need to depend on
the SDK directly.

> **Pre-release (0.0.x).** The adapter is not yet published to crates.io. The
> program is in testing, and its address will change before the mainnet
> release.

## Installation

```sh
cargo add atlas-push-oracle-anchor
```

Programs on Solana 4.x add it with `solana-v4` instead, as shown in
[Features](#features).

The program's `idl-build` feature must also enable the adapter's, or Anchor's
IDL build fails to compile:

```toml
[features]
idl-build = ["anchor-lang/idl-build", "atlas-push-oracle-anchor/idl-build"]
```

## Reading a price

Declare the Feed as `Account<'info, AtlasFeed>` in the accounts struct, then
read its price with the expected feed ID and a maximum age.

```rust,ignore
use {
    anchor_lang::prelude::*,
    atlas_push_oracle_anchor::{AtlasFeed, FeedId},
};

const BTC_USD: FeedId = FeedId::new(1);
/// Oldest accepted price, in seconds.
const MAX_AGE: u64 = 120;

#[derive(Accounts)]
pub struct ReadPrice<'info> {
    pub btc_feed: Account<'info, AtlasFeed>,
}

pub fn read_price(ctx: Context<ReadPrice>) -> Result<()> {
    let price = ctx
        .accounts
        .btc_feed
        .price_no_older_than(&Clock::get()?, MAX_AGE, BTC_USD)?;
    // Real price: price.value / 10^price.decimals
    Ok(())
}
```

A complete program with tests is available in
[`examples/consumer`](examples/consumer).

## Checks

Loading `Account<'info, AtlasFeed>` performs the following checks in order:

| Check | Error |
| --- | --- |
| The account exists | Anchor's `AccountNotInitialized` |
| The account is owned by the Atlas Push Oracle program | Anchor's `AccountOwnedByWrongProgram` |
| The Feed has not been closed | `FeedClosed` |
| The data has the length of a Feed | `InvalidDataLength` |
| The data has the discriminator of a Feed | `InvalidDiscriminator` |

Anchor loads accounts without parameters, so the feed ID cannot be checked at
this point. Instead, every read takes the expected feed ID and returns
`FeedIdMismatch` for any other feed:

- `price_no_older_than(&clock, max_age, feed_id)` returns the price if it was
  aggregated at most `max_age` seconds before the Clock time. It returns
  `PriceTooOld` for an older price and `NeverUpdated` for a Feed that has never
  been updated. The age is measured from `aggregated_ts` only. If the time since
  the price was written on chain must also be bounded, check `onchain_ts`
  against the Clock time separately.
- `price_ignoring_age(feed_id)` returns the price without checking its age. It
  also returns `NeverUpdated` for a Feed that has never been updated.

`feed_id()` and `description()` return the Feed's ID and description.

## Errors

Errors have the same codes as in the [SDK](../sdk/README.md#errors), returned
as `ProgramError::Custom(code)`. Codes start at `0x4154_0000`, where `0x4154`
is "AT" in ASCII for Atlas, so they are recognizable in transaction logs and do
not collide with the calling program's own codes. Codes are never changed or
reused.

| Error | Code |
| --- | --- |
| `InvalidDataLength` | `0x41540001` |
| `InvalidDiscriminator` | `0x41540002` |
| `FeedClosed` | `0x41540003` |
| `FeedIdMismatch` | `0x41540004` |
| `NeverUpdated` | `0x41540005` |
| `PriceTooOld` | `0x41540006` |

The SDK's `InvalidOwner` is never returned, as Anchor checks the owner and
fails with its own `AccountOwnedByWrongProgram` (3007). A missing account fails
with Anchor's `AccountNotInitialized` (3012).

## Features

| Feature | Description |
| --- | --- |
| `solana-v3` (default) | Uses the Solana 3.x crates, as `anchor-lang`'s feature of the same name |
| `solana-v4` | Uses the Solana 4.x crates. Enable it with `default-features = false` |
| `idl-build` | Required by Anchor's IDL build. Enable it from the program's own `idl-build` feature |

`solana-v3` and `solana-v4` are mutually exclusive and must match the feature
used for `anchor-lang`. A program on Solana 4.x, whose `anchor-lang` enables
`solana-v4`, adds the adapter with:

```sh
cargo add atlas-push-oracle-anchor --no-default-features --features solana-v4
```

## License

MIT
