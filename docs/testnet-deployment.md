# Testnet deployment and release playbook

This playbook deploys the Stelloc vault to **Stellar Testnet only**. It must
never be run with a Mainnet network setting, a production treasury account, or
a production secret.

## Prerequisites

- Rust stable with the `wasm32v1-none` target.
- Stellar CLI 30.x or newer (`winget install --id Stellar.StellarCLI` on
  Windows).
- A newly created, funded Testnet-only deployer identity. Store its secret in
  the operating system secure store; do not commit it or paste it into tickets.
- A clean checkout with the release commit checked out and `cargo test`
  passing.

## Build and review the artifact

From this repository root:

```powershell
cargo test --locked
stellar contract build --locked
Get-FileHash target/wasm32v1-none/release/stelloc_contracts.wasm -Algorithm SHA256
```

Use `stellar contract build` rather than a direct Cargo Wasm build: the
Soroban SDK checks that the Stellar CLI supplies its contract build metadata.

Record the commit SHA and artifact SHA-256 in
[`deployments/testnet.md`](deployments/testnet.md). A reviewer must confirm
that the commit has passed CI before deployment.

## Deploy to Testnet

Generate a dedicated identity once, using the secure store. `--fund` requests
Testnet funds; it must not be used as a production identity.

```powershell
stellar keys generate stelloc-testnet-deployer --secure-store --fund
stellar keys public-key stelloc-testnet-deployer
```

Deploy the reviewed Wasm. Save the command output: the returned `C...` value
is the immutable Testnet contract ID.

```powershell
stellar contract deploy `
  --wasm target/wasm32v1-none/release/stelloc_contracts.wasm `
  --source-account stelloc-testnet-deployer `
  --network testnet `
  --alias stelloc-vault-testnet
```

Immediately initialise the contract using a public admin address controlled by
the Testnet operational owner. This is a one-time action.

```powershell
stellar contract invoke `
  --id <TESTNET_CONTRACT_ID> `
  --source-account stelloc-testnet-deployer `
  --network testnet `
  -- initialize --admin <TESTNET_ADMIN_G_ADDRESS>
```

Record the deploy and initialize transaction hashes, returned contract ID,
artifact SHA-256, UTC timestamp, deployer public key, and release commit in
`deployments/testnet.md`. Never record a seed phrase or secret key.

## Verify the deployment

Use the deployed ID to run a read-only call and retrieve the exact Wasm that
is live on Testnet. Compare its SHA-256 with the reviewed release artifact.

```powershell
stellar contract invoke `
  --id <TESTNET_CONTRACT_ID> `
  --source-account stelloc-testnet-deployer `
  --network testnet `
  --send no -- get-allocation --id 1

stellar contract fetch `
  --id <TESTNET_CONTRACT_ID> `
  --network testnet `
  --out-file artifacts/stelloc-vault-testnet.wasm

Get-FileHash artifacts/stelloc-vault-testnet.wasm -Algorithm SHA256
```

The first call is expected to return `AllocationNotFound` before any allocation
is created. Its purpose is to confirm that the deployed interface responds.

## Upgrade and rollback safety

Do not overwrite a deployed contract as a routine release mechanism. Each
release must deploy a new contract ID, run the same Testnet verification, and
be recorded separately. Migration from an existing vault requires a reviewed,
explicit migration plan because allocation balances and approvals are
stateful.

If a release is rejected, roll back by keeping the previously approved
contract ID as the application configuration target and disabling the new ID
in the backend/frontend configuration. Do not move real funds automatically.
Document the decision, incident reference, and replacement deployment in the
deployment record.
