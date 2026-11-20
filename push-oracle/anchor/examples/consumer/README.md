# atlas-push-oracle-anchor-consumer

A minimal Anchor 1.x program reading the BTC/USD price with
[`atlas-push-oracle-anchor`](../..). It is an example to copy from and is not
deployed.

## How it works

The program has one instruction, `read_price`, taking the BTC/USD Feed account
(read-only) as `Account<'info, AtlasFeed>`. See [`src/lib.rs`](src/lib.rs).

1. Anchor loads the account, checking that it is a Feed of the Atlas program.
2. `price_no_older_than` checks the feed ID and requires a price aggregated at
   most 120 seconds ago.
3. The instruction returns the price as return data.

The feed ID and the maximum age are constants, so a caller cannot pass another
feed or a looser age.

## Testing

From the repository root, build the program and run the Mollusk tests in
[`tests/read_price.rs`](tests/read_price.rs), which cover a fresh price and
each error:

```sh
just test atlas-push-oracle-anchor-consumer
```
