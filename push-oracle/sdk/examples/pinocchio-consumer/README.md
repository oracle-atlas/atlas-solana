# atlas-push-oracle-sdk-pinocchio-consumer

Example Pinocchio program reading the BTC/USD price with
[`atlas-push-oracle-sdk`](../..). Not deployed.

- Loads the Feed account with `FeedAccount::load` and requires a price at most
  120 seconds old.
- Returns `value` (i128 LE) and `decimals` (u8) as return data.
- Fails with `ProgramError::Custom(error.code())` on an SDK error.
- The feed ID and maximum age are constants, so a caller cannot pass another
  feed or a looser age.

```sh
just test atlas-push-oracle-sdk-pinocchio-consumer
```
