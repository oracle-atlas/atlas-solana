# Atlas Solana

Solana programs and Rust SDKs for the Atlas oracle.

| Product | Program | Consumer crates |
| --- | --- | --- |
| Push Oracle | `programs/atlas-push-oracle` | `atlas-push-oracle-interface`, `atlas-push-oracle-sdk`, `atlas-push-oracle-anchor` |
| Pull Verifier | (under design) | `atlas-pull-verifier-interface`, `atlas-pull-verifier-sdk`, `atlas-pull-verifier-anchor` |

## Layout

```text
programs/        on-chain programs (not published)
push-oracle/     interface / sdk / anchor crates for the push oracle
pull-verifier/   interface / sdk / anchor crates for the pull verifier
```

## License

- `programs/`: Business Source License 1.1 (terms to be published).
- Everything else (interfaces, SDKs, Anchor adapters): MIT, see [`LICENSE-MIT`](LICENSE-MIT).
