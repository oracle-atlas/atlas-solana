# atlas-push-oracle-sdk

Rust SDK for reading **Atlas Push Oracle** price feeds on Solana.

- Reads Feed accounts directly, no CPI.
- `no_std` and framework-agnostic: it takes the account's owner and data as
  bytes, so it works with any version of Pinocchio, `solana-program` and
  Anchor, and off chain.
- Safe by default: loading checks the account's identity, and reading the
  price requires a maximum age.

> Pre-release (0.0.x). The program is in testing and its address will change
> before the mainnet release.

## Reading a price

```rust,ignore
use atlas_push_oracle_sdk::{FeedAccount, FeedId};

let feed = FeedAccount::load(account_owner, &data, FeedId::new(1))?;
let price = feed.price_no_older_than(clock.unix_timestamp, 120)?;
// real price = price.value / 10^price.decimals
```

`account_owner` is the owner of the account you read, taken from the account
itself. Never pass the Atlas program ID there, or the owner check is void.

### Pinocchio

```rust,ignore
let data = account.try_borrow()?;
let feed = FeedAccount::load(account.owner().as_array(), &data, FeedId::new(1))?;
```

### solana-program

```rust,ignore
let data = account.try_borrow_data()?;
let feed = FeedAccount::load(&account.owner.to_bytes(), &data, FeedId::new(1))?;
```

### Anchor

```rust,ignore
/// CHECK: verified by `FeedAccount::load`.
pub btc_feed: UncheckedAccount<'info>,

let data = ctx.accounts.btc_feed.try_borrow_data()?;
let feed = FeedAccount::load(&ctx.accounts.btc_feed.owner.to_bytes(), &data, FeedId::new(1))?;
```

## What is checked

`FeedAccount::load` checks, in order:

1. the account is owned by the Atlas Push Oracle program,
2. it is not a closed feed (`FeedClosed`),
3. its data is a Feed's length and discriminator,
4. it holds the expected feed ID.

The Feed address is not derived: the program only creates a Feed at the
canonical PDA of its feed ID, so these checks prove the identity.

`price_no_older_than(now, max_age)` then requires the price to have been
aggregated at most `max_age` seconds before `now`, the Clock `unix_timestamp`.
Feeds are pushed at most once a minute, so a `max_age` below 60 seconds will
often fail. A Feed created but never updated returns `NeverUpdated`.

`price_ignoring_age()` skips the age check and returns `None` for a Feed never
updated. Use it only when you check the timestamps yourself.

## Errors

`SdkError` is a plain enum to `match` or map to your own errors. `code()`
returns `0x4154_0000` plus the variant index ("AT" in ASCII), clear of your
program's own codes:

```rust,ignore
let feed = FeedAccount::load(owner, &data, feed_id).map_err(|e| ProgramError::Custom(e.code()))?;
```

## Off chain

The `client` feature adds `feed_address(feed_id)` to derive a Feed address and
`FeedAccount::load_any` to load a Feed without knowing its feed ID. Do not use
`load_any` on chain.

License: MIT
