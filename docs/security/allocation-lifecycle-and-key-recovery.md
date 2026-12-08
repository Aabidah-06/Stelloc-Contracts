# Allocation lifecycle and emergency key rotation — issues #12–#14

## State-transition matrix

| From | Allowed next state | Trigger / requirements |
| --- | --- | --- |
| Created | Configured | Successful initial policy validation; same invocation |
| Configured | Funded, Paused, Expired, Closed | First positive deposit, governance pause, ledger expiry, owner close with zero balance |
| Funded | Active, Paused, Expired | First successful funding immediately promotes to Active; governance pause; ledger expiry |
| Active | Paused, Expired, Closed | Governance pause; expiry; owner close only with zero balance |
| Paused | Configured, Active, Expired | Governance resume (balance-dependent); ledger expiry |
| Expired | Refunded, Closed | Any caller's fixed refund with positive balance; owner close with zero balance |
| Closed | None | Terminal |
| Refunded | None | Terminal |

Every **persisted** state transition emits `AllocationStateChanged` and is checked against this matrix. The getter may derive Expired before a keeper submits `sync_allocation_state`. Stellar has no automatic time-triggered contract invocation: until a call persists it, no on-chain expiry transition event exists. Failed transactions rollback the transition and its event together.

## Authority, revocation and key ceremony

- Bootstrap `initialize(admin)` is deliberately kept for API continuity, but the bootstrap key **cannot** change token policy before `configure_governance(signers, threshold)`, which needs at least two unique signers, all initial signers' consent and the bootstrap key's authorization. The new signer set is immutable except by threshold-authorized rotation.
- `set_token_allowed(token, allowed, approvals)`, `rotate_governance(new_signers, threshold, approvals)`, `rotate_allocation_roles(id, new_owner, new_approver, approvals)`, `pause_allocation(id, approvals)` and `resume_allocation(id, approvals)` require a distinct authorized quorum. New signers and replacement owner/approver separately consent.
- `rotate_allocation_roles` replaces both actors and increments the allocation's role epoch. **All unexecuted requests created under earlier epochs fail approval/execution**. Approved-but-unexecuted requests stay visible as historical evidence but are not spendable. Users must submit a fresh request. Unreserved funds remain available and the original refund address is unchanged.
- No one should advertise two keys controlled by one person as independent custody. Use independent hardware-backed signers, offline recovery plans and out-of-band membership verification; avoid embedding signer secrets in automation.
- A compromised single signer cannot pass a 2+ threshold. **If enough quorum signers are lost or compromised, on-chain recovery may be impossible;** a new deployment and independently reviewed migration may be required. Don't misrepresent threshold signing as universally recoverable.
- Before expiry, governance can pause funding/payment activity. After expiry anyone can call `reclaim_expired` and the contract sends **all remaining funds only to the immutable original refund destination**, regardless of paused state. There is no administrator override.

## Invariants and tests

Run `cargo test --locked`, `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings` and a Testnet Wasm build for the modified source. Added tests cover duplicate/unauthorized signers, threshold decisions, rotation, stale payment invalidation, state matrix 64 pairs, pause/resume, expiry, refunds and terminal closure. These tests use mocked Soroban authorization for unit behavior; independent reviewers must also simulate adversarial signer trees and live transaction order.

## Deployment compatibility

The token-policy entrypoint ABI changes from two to **three** parameters, adding the quorum approval addresses. Clients and backend preparation paths must update *before* switching contract IDs. Do not point old production clients at this candidate. Existing Testnet deployments are unchanged. Historical pinned release manifest and signed review scope are not evidence for this new candidate.
