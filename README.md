# Atlas Solana

Solana programs and Rust SDKs for the Atlas oracle.

| Product | Program | Consumer crates |
| --- | --- | --- |
| Push Oracle | `programs/atlas-push-oracle` | `atlas-push-oracle-interface`, `atlas-push-oracle-sdk`, `atlas-push-oracle-anchor` |
| Pull Verifier (in development) | `programs/atlas-pull-verifier` | `atlas-pull-verifier-interface`, `atlas-pull-verifier-sdk`, `atlas-pull-verifier-anchor` |

## Layout

```text
programs/        on-chain programs (not published)
push-oracle/     interface / sdk / anchor crates for the push oracle
pull-verifier/   interface / sdk / anchor crates for the pull verifier
```

## License

- `programs/atlas-push-oracle`: Business Source License 1.1, see
  [`licenses/BUSL-PUSH-ORACLE`](licenses/BUSL-PUSH-ORACLE).
- `programs/atlas-pull-verifier`: Business Source License 1.1, see
  [`licenses/BUSL-PULL-VERIFIER`](licenses/BUSL-PULL-VERIFIER).
- Everything else (interfaces, SDKs, Anchor adapters, CLI, examples): MIT, see
  [`licenses/MIT`](licenses/MIT).
