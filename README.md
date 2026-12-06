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


## About Stelloc

Stelloc is a purpose-bound treasury system built on Stellar and Soroban for organisations managing grants, departmental budgets, payroll and other earmarked funds.

**Problem:** Conventional treasury balances do not enforce what money may be spent on, who may receive it or who must approve a payment. Organisations often rely on manual checks and fragmented audit records.

**Solution:** Stelloc associates funds with explicit allocation policies and enforces payment restrictions in a Soroban vault. Independent approval, recipient allowlists, spending limits and expiry rules make spending verifiable rather than dependent solely on an application administrator.

### Why Stellar?

Stellar provides the settlement network, token infrastructure and public transaction records; Soroban supplies programmable enforcement. Stelloc demonstrates how these capabilities can support accountable grant disbursement and organisational treasury workflows. Its separated architecture also gives ecosystem contributors reusable integration examples.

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
