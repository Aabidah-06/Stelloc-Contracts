# Stelloc Contracts

**Soroban vault infrastructure for programmable, purpose-bound treasury spending on Stellar.**

Stelloc Contracts is the financial enforcement layer of Stelloc. It holds Stellar tokens in a vault and accounts for them through named allocations. Each allocation commits to an owner, a separate approver, permitted recipients, a payment limit, a ledger expiry and an immutable refund destination.

## What the contracts solve

A transfer to an ordinary treasury account does not inherently restrict how the recipient spends the funds. Grant providers, organisations and departmental finance teams must otherwise depend on administrative controls and retrospective audits. Stelloc encodes spending conditions in the vault so that a payment must satisfy the committed policy before tokens can settle.

## On-chain guarantees and boundaries

| Mechanism | Enforcement |
| --- | --- |
| Allocation accounting | Deposits are credited to individual allocation balances. |
| Recipient restrictions | Payment recipients must belong to the committed allowlist. |
| Independent approval | Owner and approver must be distinct; approval applies to the exact request. |
| Spending policy | The vault checks limits, balance and expiry before settlement. |
| Expiry recovery | Remaining funds return only to the precommitted refund destination. |
| Token admission | The administrator controls which token contracts may back new allocations, not allocation spending. |
| Auditability | Contract events provide public evidence of allocation and payment activity. |

These controls do not prove the real-world purpose of a recipient's subsequent spending. They enforce the on-chain policy, not off-chain invoices or legal compliance.

## Why this matters to Stellar

Stelloc applies Soroban's programmable authorization and token interfaces to grant disbursement, restricted budgets and organisational finance. It demonstrates a reusable vault pattern in which application services cannot override financial policy, while Stellar provides settlement and public transaction evidence.

## Architecture and repositories

| Repository | Responsibility |
| --- | --- |
| [Stelloc-Frontend](https://github.com/Stellocation/Stelloc-Frontend) | Dashboard, user interaction and wallet signing |
| [Stelloc-Backend](https://github.com/Stellocation/Stelloc-Backend) | Organisation metadata, unsigned transaction preparation, relay and event indexing |
| [Stelloc-Contracts](https://github.com/Stellocation/Stelloc-Contracts) | On-chain allocation policy, balances, approval and settlement |

The dashboard requests unsigned transaction XDR from the API; the wallet signs it and the API can relay the signed envelope to Stellar RPC. The Soroban vault enforces policy and emits events, which the backend indexes for audit views. Off-chain records do not override on-chain balances or permissions.

## Project status and evidence

Development and evaluation are Testnet-first. The contracts repository records an initial deployment and a subsequent isolated rehearsal on December 6, 2026. The latter verified a zero-balance allocation and matching event without moving tokens. See the [public deployment record](https://github.com/Stellocation/Stelloc-Contracts/blob/main/docs/deployments/testnet.md). Mainnet remains blocked pending independent security review and operational sign-offs; the rehearsal is not evidence of production readiness.

## Repository structure and tooling

- `src/lib.rs`: vault implementation, public interface and unit tests.
- `Cargo.toml`: Rust 2021 crate, Soroban SDK dependency and release profile.
- `rust-toolchain.toml`: pinned Rust toolchain.
- `release/manifest.json`: release verification metadata.
- `scripts/`: release verification tooling.
- `docs/`: deployment records and independent security review scope.

Clone with `git clone https://github.com/Stellocation/Stelloc-Contracts.git` and enter the directory. Install Rust through rustup and use the Stellar CLI version specified by the release manifest. Run the locked tests below; use the release verification procedure for reproducible Wasm builds and deployment.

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

## Contributing

Contributions are welcome. Choose an issue in this repository, discuss scope with maintainers, fork the repository and create a focused branch. Run the quality commands above before opening a pull request. Include a summary, test evidence and any integration or configuration impact. Never commit secrets, wallet keys or production credentials. Report suspected vulnerabilities privately to the maintainers rather than publishing exploit details.

## License

See [LICENSE](LICENSE) for the repository's Apache 2.0 license.

Maintained by [Stellocation](https://github.com/Stellocation).
