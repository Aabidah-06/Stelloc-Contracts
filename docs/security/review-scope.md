# Independent Soroban security review scope

> **Historical review target only.** The frozen source SHA and Wasm digest below predate the threshold-governance, role-rotation and lifecycle changes proposed for issues #10–14. They **must not** be used to attest to the new source. See [the new candidate audit gate](independent-audit-gate.md) and [threat model](allocation-vault-threat-model.md). An independent reviewer must establish and sign a fresh final source/Wasm pair.

## Status and immutable target

| Field | Audit target |
| --- | --- |
| Repository | `Stellocation/Stelloc-Contracts` |
| Source commit | `8ccba261cd567df75bdf64633dde34416803d689` |
| Wasm SHA-256 | `54328f91525a66bedecc0b641da151c5a62eb37d015f67dcd09627b3641467ba` |
| Wasm size | `12,806 bytes` |
| Rust | `1.100.1` |
| Stellar CLI | `30.0.1` |
| Soroban SDK | `30.0.0` from `Cargo.lock` |
| Reviewer | **Unassigned — independent reviewer required** |
| Mainnet status | **BLOCKED** |

Any contract-source, dependency, compiler-profile or generated-Wasm change
invalidates this target and requires a new hash plus reviewer confirmation.

## System purpose and assets

The vault holds allowlisted Stellar tokens and divides their balance into
purpose-bound allocations. The security assets are:

- tokens held at the contract address;
- per-allocation balance accounting;
- owner, independent approver, allowed-recipient, payment-limit and expiry
  policy;
- precommitted post-expiry refund destination;
- payment request, approval and execution state;
- public events consumed for audit/indexing.

The core solvency invariant is that the sum of live internal allocation
balances for an allowlisted token must not exceed that token's real balance at
the vault. Every successful payout or reclaim must reduce exactly one
allocation by exactly the amount transferred.

## Roles and trust boundaries

- **Administrator:** initialized once and may add/remove token addresses for
  future allocation creation. The administrator cannot move allocation funds,
  rewrite policies, approve payments, pause the contract or upgrade Wasm.
- **Allocation owner:** creates policy, deposits tokens and requests payments.
- **Approver:** must differ from the owner and authorizes an exact payment.
- **Recipient:** can receive only when precommitted in the allocation.
- **Refund address:** receives the entire unspent balance after expiry; it is
  immutable after allocation creation.
- **Executor/reclaimer:** either action may be submitted by anyone because its
  destination and amount are already constrained by state.
- **Token contract:** untrusted until the administrator allowlists the exact
  address. Mainnet governance must allowlist only reviewed SAC/SEP-41 assets.

## In-scope entrypoints

`initialize`, `set_token_allowed`, `is_token_allowed`, `create_allocation`,
`deposit`, `request_payment`, `approve_payment`, `execute_payment`,
`reclaim_expired`, `get_allocation`, and `get_payment`.

The reviewer must trace all success and failure paths, storage writes,
authorization trees, cross-contract token calls and emitted events.

## Required review questions

1. **Authorization:** can any caller impersonate the administrator, owner or
   approver, bypass independent approval, or change an existing policy?
2. **Token transfers/accounting:** do deposit, execution and reclaim preserve
   internal/external balance invariants on success and rollback on failure?
3. **Cross-contract assumptions:** can a malformed or malicious token exploit
   call ordering, authorization, return decoding or partial state?
4. **Integer handling:** can amounts, balances, IDs, ledger arithmetic or TTL
   constants overflow, underflow or panic unexpectedly?
5. **Events:** do events uniquely and accurately describe every state change
   needed by the backend audit index?
6. **Expiry/refund:** are boundary ledgers consistent, are late deposits and
   approvals rejected, and can expired funds go anywhere except the immutable
   refund address?
7. **Recipient/limit rules:** are empty or oversized policies rejected and are
   recipient, balance and per-payment limits rechecked at execution?
8. **Storage lifetime:** are instance code/config, token policies,
   allocations and payments extended appropriately, and is operational
   restoration behavior understood?
9. **Admin/upgrade capability:** confirm there is no in-place upgrade, pause,
   arbitrary withdrawal or admin payment path. Assess the explicit new-contract
   migration model and its operational consequences.
10. **Denial of service/resource use:** examine bounded recipients, storage
    growth, event size, public execution/reclaim, archived state and hostile
    transaction ordering.

## Deliberate design decisions for reviewer challenge

- Requests do not reserve balance. Several requests may be approved; the first
  valid execution consumes balance and later executions revalidate/fail.
- Anyone may execute an approved payment or reclaim an expired balance, but
  cannot choose the destination or amount.
- Removing a token from the allowlist blocks only new allocations. Existing
  allocations retain their immutable token and must remain settleable.
- There is no contract upgrade or pause function. A defect requires a new
  deployment and separately reviewed migration procedure.
- TTL renewal occurs on normal access. Operations must monitor TTL and restore
  archived persistent entries if an allocation is dormant beyond the target.

## Out of scope

Frontend/backend correctness, wallet software, organizational key custody,
legal treatment of restricted funds, Mainnet deployment operations and the
economic behavior of an allowlisted token are reviewed in their own gates.
They remain relevant integration assumptions and should be called out if they
invalidate a contract guarantee.

## Reproduction commands

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File `
  scripts/verify-release.ps1 -Network testnet -RequireClean
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo audit --locked
```

The first command must rebuild the exact Wasm digest in the table above. A
reviewer should repeat it in a fresh clone and record operating system plus
command outputs in the signed report.

## Subsequent unaudited PR candidate (#15–#19)

The source/Wasm identities above are historical. They exclude the new budget, recipient, payment-quorum, timelock, and global emergency-pause features. Any release including these changes needs its own reviewed source commit, Wasm SHA-256, and independent report. See [new candidate controls](budget-quorum-timelock-pause.md).
