# atlas-push-oracle-sdk-native-consumer

A minimal `solana-program` program reading the BTC/USD price with
[`atlas-push-oracle-sdk`](../..). It is an example to copy from and is not
deployed. The same program written with Pinocchio is in
[`pinocchio-consumer`](../pinocchio-consumer).

## How it works

The program has one instruction, taking the BTC/USD Feed account (read-only).
See [`src/lib.rs`](src/lib.rs).

1. Loads the Feed with `FeedAccount::load`, passing the owner read from the
   account itself.
2. Requires a price aggregated at most 120 seconds ago with
   `price_no_older_than`.
3. Returns the price as return data.

The feed ID and the maximum age are constants, so a caller cannot pass another
feed or a looser age.

## Testing

From the repository root, build the program and run the Mollusk tests in
[`tests/read_price.rs`](tests/read_price.rs), which cover a fresh price and
each error:

```sh
just test atlas-push-oracle-sdk-native-consumer
```
