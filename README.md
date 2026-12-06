# Stelloc Contracts

Soroban smart contracts that enforce purpose-bound organizational spending on
Stellar. Funds are held by the vault contract and accounted for in named
allocations such as `education`, `healthcare`, or `payroll`.

An allocation has its own token balance, authorised recipient list, expiry,
payment limit, owner, independent approver, and immutable refund destination.
A payment cannot settle until the contract verifies those restrictions and the
designated approver authorises the exact request. After expiry, unspent funds
can return only to the address committed in the allocation policy.

The contract rejects an allocation whose owner and approver are the same
address. This keeps the first release's approval rule enforceable on-chain.

## MVP lifecycle

1. An owner creates an allocation and deposits a Stellar token into the vault.
2. The owner requests a payment to an approved recipient.
3. The allocation's approver approves that exact request.
4. Anyone may execute the approved request; the vault transfers the token and
   creates an immutable event trail.
5. After expiry, anyone may trigger return of the remaining balance to the
   policy's precommitted refund address.

This repository is the authority for allocation balances and payment rules.
The backend indexes events and supplies application data; the frontend creates
and signs user transactions. Neither can bypass the contract's rules.

## Current public interface

- `initialize`: establishes the one-time vault administrator.
- `set_token_allowed` and `is_token_allowed`: govern which reviewed token
  contracts may back new allocations.
- `create_allocation`: accepts one typed policy containing the owner,
  independent approver, refund address, allowlisted token, 1–50 recipients,
  limit, and future ledger expiry.
- `deposit`: transfers tokens into the vault and credits its allocation.
- `request_payment`, `approve_payment`, and `execute_payment`: enforce the
  request → approval → settlement lifecycle.
- `get_allocation` and `get_payment`: expose the current on-chain records.
- `reclaim_expired`: atomically returns the complete unspent balance to the
  immutable refund address after expiry.

The administrator cannot move allocation funds, approve payments, pause the
contract, modify an existing policy, or upgrade its Wasm.

## Local development

```sh
cargo test --locked
```

The release toolchain, CLI download and expected Wasm digest are pinned in
[`release/manifest.json`](release/manifest.json). Run the same fail-closed
verification used by CI before a deployment:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File `
  scripts/verify-release.ps1 -Network testnet -RequireClean
```

Use the [Testnet rehearsal playbook](docs/testnet-deployment.md) for test
deployments and the gated [Mainnet checklist](docs/mainnet-deployment.md) for a
production release decision. Public Testnet transaction, contract, artifact
and event evidence is recorded in
[`docs/deployments/testnet.md`](docs/deployments/testnet.md). Never use or
record production treasury keys during development.

## Security review

Read [SECURITY.md](SECURITY.md) before reporting a vulnerability. The frozen
independent-review target, trust model and required review questions are in
[`docs/security/review-scope.md`](docs/security/review-scope.md). The maintainer
self-review does not satisfy the independent Mainnet gate: issue #4 remains
blocked until a separate reviewer signs the completed report and all critical
or high findings are resolved and retested.
