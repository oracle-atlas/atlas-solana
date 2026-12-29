# Atlas Solana developer commands. Run `just` to list them.

set shell := ["bash", "-euo", "pipefail", "-c"]

# Load personal settings from `.env`, see `.env.example`.
set dotenv-load

# List available recipes.
default:
    @just --list

# Example: just build atlas-push-oracle
# Build one program for SBF v3 (built alone so other programs' features don't leak in).
build program:
    cargo build-sbf --manifest-path "$(just _manifest {{program}})" --arch v3

# Path of a workspace crate's Cargo.toml, found by its package name.
_manifest crate:
    @cargo pkgid -p {{crate}} | sed -e 's|^path+file://||' -e 's|#.*|/Cargo.toml|'

# Example: just size atlas-push-oracle
# Build a program and print the size of its .so.
size program: (build program)
    @wc -c < target/deploy/{{replace(program, '-', '_')}}.so | awk '{ printf "%d bytes (%.2f KiB)\n", $1, $1 / 1024 }'

# Example: just test atlas-push-oracle
# Build a program, then run its tests (tests load the built .so).
test program: (build program)
    cargo test -p {{program}}

# Example: just bench atlas-push-oracle
# Writes benches/compute_units.md, adding a table on top only when a number
# changes, older ones stay below.
# Build a program, then run its benches/compute_units.rs to record compute units.
bench program: (build program)
    cargo bench -p {{program}} --bench compute_units

# Example: just deploy atlas-push-oracle devnet /path/to/program-keypair.json /path/to/authority-keypair.json
# `cluster`: devnet, testnet, mainnet-beta or an RPC URL. `upgrade_authority` signs and pays.
# Test a program, then deploy it at the address of `program_keypair`, or upgrade it there.
deploy program cluster program_keypair upgrade_authority: (_check-program-keypair program program_keypair) (test program)
    solana program deploy target/deploy/{{replace(program, '-', '_')}}.so \
        --url {{cluster}} \
        --program-id {{program_keypair}} \
        --keypair {{upgrade_authority}} \
        --upgrade-authority {{upgrade_authority}}

# Fail unless `program_keypair` is for the Push Oracle's hardcoded address. Other programs have none.
_check-program-keypair program program_keypair:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "{{program}}" != atlas-push-oracle ]; then exit 0; fi
    # `--cluster` is required but does not affect the address.
    expected=$(cargo run -q -p atlas-push-oracle-cli -- --cluster devnet program-id)
    actual=$(solana-keygen pubkey {{program_keypair}})
    if [ "$actual" != "$expected" ]; then
        echo "Wrong program keypair: its address is $actual, expected $expected" >&2
        exit 1
    fi

# Example: just push-oracle devnet config
#          just push-oracle devnet feed 1
#          just push-oracle devnet set-admin <A>,<B> true,false --send
#          just push-oracle devnet set-reporter <A>,<B>,<C> true,true,true --send
#          just push-oracle devnet create-feed 1,2,3 BTC/USD,ETH/USD,SOL/USD --decimals 18 --send
# `cluster`: devnet or mainnet-beta. Keypair paths in `args` must be absolute,
# `-k` defaults to the cluster's keypair in `.env`.
# Run the Push Oracle CLI on `cluster`, passing `args` to it.
push-oracle cluster *args:
    cargo run -q -p atlas-push-oracle-cli -- --cluster {{cluster}} {{args}}

# Example: just generate-push-oracle-idl
# Regenerate push-oracle/interface/idl/atlas_push_oracle.json, then check it against the interface.
generate-push-oracle-idl:
    cd push-oracle/interface/idl && npm ci --no-fund --no-audit && node generate.mjs
    cargo test -p atlas-push-oracle-interface --test idl

# Example: just upload-push-oracle-idl devnet
# `cluster`: devnet or mainnet-beta. Signed by the cluster's keypair in `.env`, which must be
# the upgrade authority. Running it again replaces the IDL on chain.
# Regenerate the IDL, then upload it as the program's canonical IDL with the Program Metadata Program.
upload-push-oracle-idl cluster: generate-push-oracle-idl
    #!/usr/bin/env bash
    set -euo pipefail
    # Always the public RPC: the CLI confirms through the RPC's WebSocket with
    # `slotSubscribe`, which some RPC providers do not support.
    case "{{cluster}}" in
        devnet) prefix=ATLAS_DEVNET rpc=https://api.devnet.solana.com ;;
        mainnet-beta) prefix=ATLAS_MAINNET rpc=https://api.mainnet-beta.solana.com ;;
        *) echo "cluster must be devnet or mainnet-beta" >&2; exit 1 ;;
    esac
    keypair_var="${prefix}_KEYPAIR_PATH"
    keypair="${!keypair_var:?set $keypair_var in .env}"
    program_id=$(cargo run -q -p atlas-push-oracle-cli -- --cluster {{cluster}} program-id)
    cd push-oracle/interface/idl
    npx program-metadata --keypair "$keypair" --rpc "$rpc" write idl "$program_id" atlas_push_oracle.json

# Example: just lint atlas-push-oracle
# Check formatting, clippy (also with all features for the SDK) and (for programs) SBF compiler warnings and stack-frame overflows for one crate.
lint crate:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo fmt -p {{crate}} --check
    cargo clippy -p {{crate}} --all-targets -- -D warnings
    # The SDK's `client` feature compiles extra code, checked with all features.
    if [ "{{crate}}" = atlas-push-oracle-sdk ]; then
        cargo clippy -p {{crate}} --all-targets --all-features -- -D warnings
    fi
    manifest=$(just _manifest {{crate}})
    if grep -q '"cdylib"' "$manifest"; then
        # Clippy only sees the empty host crate (and the tests) and is not shipped
        # for SBF. The on-chain code is checked through the SBF build's warnings.
        out=$(cargo build-sbf --manifest-path "$manifest" --arch v3 2>&1) || { echo "$out"; exit 1; }
        if grep -qE '^warning: `[^`]+` \(lib\) generated|overflows the maximum allowed frame space' <<<"$out"; then echo "$out"; exit 1; fi
    fi
