# Dependency advisory reachability assessment

Assessment date: 2026-12-06

This is a narrow, temporary exception record for advisories that cannot reach
the deployed Soroban contract. It is not a claim that the affected packages
are safe in every application. The independent reviewer must confirm the
dependency trees and conclusions below.

## Remediation performed

The audit candidate upgrades from Soroban SDK 29.0.1 to 30.0.0. That moves
`heapless` from 0.8.0 to the patched 0.9.4 line and brings the Stellar XDR and
Soroban environment packages onto their 30.0.x releases.

## Temporary exceptions

### RUSTSEC-2026-0387: crypto-bigint 0.5.5

The affected crate remains below `soroban-env-host` through the host's
`k256`/`p256` verification dependencies. It is absent from the deployed graph:

```text
cargo tree --target wasm32v1-none -e normal -i crypto-bigint@0.5.5
warning: nothing to print
```

Stelloc does not compile `soroban-env-host` into its Wasm and does not perform
native secret-key arithmetic. The vulnerable timing behavior is therefore not
reachable in the deployed contract. The native host exists only for local/CI
simulation and tests.

### RUSTSEC-2026-0620: curve25519-dalek 4.1.3

The old crate remains below host-only `ed25519-dalek`. It is also absent from
the deployed graph:

```text
cargo tree --target wasm32v1-none -e normal -i curve25519-dalek@4.1.3
warning: nothing to print
```

In addition, the advisory applies to the AVX-512 backend. Stelloc's pinned
stable toolchain and CI do not enable the affected AVX-512 backend flags. The
Soroban 30 host also directly uses patched `curve25519-dalek` 5.1.0, but its
legacy Ed25519 dependency still retains 4.1.3.

## Controls and expiry

- `.cargo/audit.toml` ignores only these two exact advisory IDs; all other
  vulnerabilities continue to fail the RustSec job.
- The exceptions must be deleted when the Stellar/Soroban dependency graph no
  longer contains the affected host-only versions.
- Any move of either package into the `wasm32v1-none` normal dependency graph
  invalidates this assessment and blocks release.
- Every Soroban SDK or lockfile update must rerun the three target-specific
  `cargo tree` commands above and update this record.
- This exception does not waive the independent security review or authorize a
  Mainnet deployment.
