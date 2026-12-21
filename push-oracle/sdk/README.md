# atlas-push-oracle-sdk

Rust SDK for reading **Atlas Push Oracle** price feeds on Solana, from on-chain
programs and off-chain code.

The SDK reads Feed accounts directly, without a CPI into the oracle program. It
is `no_std` and has no dependency on any Solana framework: it operates on the
account's owner and data as raw bytes, and is therefore compatible with any
version of Pinocchio and `solana-program`. Reads are checked by default:
loading a Feed verifies the account's identity, and reading its price requires
a maximum age.

> **Pre-release (0.0.x).** The SDK is not yet published to crates.io. The
> program is in testing, and its address will change before the mainnet
> release.

## Installation

```sh
cargo add atlas-push-oracle-sdk
```

Anchor programs install [`atlas-push-oracle-anchor`](../anchor) instead.

Off-chain code enables the `client` feature for the
[off-chain helpers](#off-chain-helpers):

```sh
cargo add atlas-push-oracle-sdk --features client
```

## Reading a price

A price is read in two steps: load the Feed, then read its price with a
maximum age. `now` is the Clock `unix_timestamp`.

```rust,ignore
use atlas_push_oracle_sdk::{FeedAccount, FeedId, FeedPrice, SdkError};

const BTC_USD: FeedId = FeedId::new(1);
/// Oldest accepted price, in seconds.
const MAX_AGE: u64 = 120;

fn btc_price(account_owner: &[u8; 32], data: &[u8], now: i64) -> Result<FeedPrice, SdkError> {
    let feed = FeedAccount::load(account_owner, data, BTC_USD)?;
    feed.price_no_older_than(now, MAX_AGE)
}
```

The instruction handler calls `btc_price` with the owner and data of the Feed
account:

```rust,ignore
// Pinocchio
let data = account.try_borrow()?;
let price = btc_price(account.owner().as_array(), &data, now)
    .map_err(|error| ProgramError::Custom(error.code()))?;
// Real price: price.value / 10^price.decimals

// solana-program
let data = account.try_borrow_data()?;
let price = btc_price(&account.owner.to_bytes(), &data, now)
    .map_err(|error| ProgramError::Custom(error.code()))?;
```

`account_owner` **must** be the owner recorded in the account being read.
Passing the Atlas program ID instead makes the owner check always succeed, in
which case an account holding forged Feed data would be accepted as the Feed.

Anchor programs should use [`atlas-push-oracle-anchor`](../anchor), which
provides the Feed as `Account<'info, AtlasFeed>`.

Complete programs with tests are available for both frameworks:
[`examples/pinocchio-consumer`](examples/pinocchio-consumer) and
[`examples/native-consumer`](examples/native-consumer).

## Checks

`FeedAccount::load` performs the following checks in order and returns the
error of the first one that fails:

| Check | Error |
| --- | --- |
| The account is owned by the Atlas Push Oracle program (`PROGRAM_ID`) | `InvalidOwner` |
| The Feed has not been closed | `FeedClosed` |
| The data has the length of a Feed | `InvalidDataLength` |
| The data has the discriminator of a Feed | `InvalidDiscriminator` |
| The Feed holds the expected feed ID | `FeedIdMismatch` |

The account address is not checked. The program creates a Feed only at the PDA
of its feed ID, so the owner, discriminator and feed ID together identify the
account, and deriving the PDA is unnecessary.

`price_no_older_than(now, max_age)` then checks the age of the price. `now` is
the Clock `unix_timestamp`, and `max_age` is in seconds.

- The age is measured from `aggregated_ts` only. An `aggregated_ts` later than
  `now`, caused by clock drift, counts as an age of 0, and `aggregated_ts` can
  be later than `onchain_ts`. If the time since the price was written on chain
  must also be bounded, check `onchain_ts` against `now` separately.
- A price older than `max_age` returns `PriceTooOld`.
- A Feed that has been created but never updated returns `NeverUpdated`.

`price_ignoring_age()` returns the price without checking its age, and also
returns `NeverUpdated` for a Feed that has never been updated. It is intended
for callers that validate the timestamps themselves.

## API

| Item | Description |
| --- | --- |
| `PROGRAM_ID` | Address of the Atlas Push Oracle program, as `[u8; 32]` |
| `FeedId` | Feed ID. `FeedId::new(u32)` stores it as 4 big-endian bytes |
| `FeedAccount::load` | Loads a Feed account and checks its identity |
| `FeedAccount::price_no_older_than` | Returns the price if it is not older than the maximum age |
| `FeedAccount::price_ignoring_age` | Returns the price without an age check |
| `FeedAccount::feed_id`, `description` | Return the Feed's ID and description, such as `BTC/USD` |
| `FeedPrice` | Price with `value`, `decimals`, `aggregated_ts`, `onchain_ts` and `onchain_slot` |
| `FeedPrice::no_older_than` | Returns the price if it is not older than the maximum age |
| `SdkError` | Errors returned by the functions above |

## Errors

`SdkError` is a plain enum that can be matched or converted into the caller's
own error type. `code()` returns its `u32` error code. Codes start at
`0x4154_0000`, where `0x4154` is "AT" in ASCII for Atlas, so they are
recognizable in transaction logs and do not collide with the calling
program's own codes. Codes are never changed or reused.

| Error | Code |
| --- | --- |
| `InvalidOwner` | `0x41540000` |
| `InvalidDataLength` | `0x41540001` |
| `InvalidDiscriminator` | `0x41540002` |
| `FeedClosed` | `0x41540003` |
| `FeedIdMismatch` | `0x41540004` |
| `NeverUpdated` | `0x41540005` |
| `PriceTooOld` | `0x41540006` |

## Off-chain helpers

The `client` feature adds two helpers for off-chain code:

- `feed_address(feed_id)` derives the address of a Feed.
- `FeedAccount::load_any(account_owner, data)` loads a Feed without checking
  its feed ID, for example to list all Feeds. It must not be used on chain,
  where it would accept any Feed in place of the expected one.

## License

MIT
