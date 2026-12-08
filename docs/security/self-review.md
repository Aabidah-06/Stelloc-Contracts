# Maintainer security self-review

This is remediation history and reviewer context, **not** the independent
report required by issue #4.

## Findings and remediation

| ID | Initial severity | Finding | Remediation | Verification |
| --- | --- | --- | --- | --- |
| SR-01 | High | Any supplied token address could back an allocation, making accounting depend on arbitrary contract behavior. | Administrator-controlled allowlist gates new allocation tokens. Existing allocations remain immutable. | `only_allowlisted_tokens_can_back_new_allocations` |
| SR-02 | High | Unspent tokens became unusable after expiry because no constrained recovery path existed. | Allocation policy commits a refund address; after expiry anyone can atomically return the full balance only to it. | `expired_balance_is_reclaimed_only_to_the_precommitted_address` |
| SR-03 | Medium | Instance/code and long-lived state had incomplete TTL renewal coverage. | Every public call renews instance/code TTL; active token policy, allocation and payment entries renew persistent TTL. | `active_contract_and_allocation_state_receive_long_ttl` |
| SR-04 | Medium | Token interactions occurred before final local balance/payment writes. | Deposit, execution and reclaim now apply effects before external transfer; Soroban atomic rollback preserves state if transfer fails. | Payment isolation and reclaim tests plus manual call-order review |
| SR-05 | Medium | Deposits and approvals could be accepted after allocation expiry, producing misleading state or trapped funds. | Both actions reject ledgers after expiry; execution already revalidates expiry. | `rejects_deposits_and_approvals_after_expiry` |
| SR-06 | Low | `NextPaymentId + 1` was not checked explicitly. | `checked_add` returns `PaymentIdOverflow` before any payment state write. | `payment_identifier_cannot_wrap_or_create_partial_state` |
| SR-07 | Medium | Allocation creation allowed empty recipients, already-expired policy, and unbounded recipient vectors. | Typed `AllocationPolicy` validates future expiry, 1–50 recipients, positive limit and independent approver. | `allocation_policy_rejects_empty_recipients_and_nonfuture_expiry` |
| SR-08 | Low | Events omitted policy fields needed to independently reconcile state. | Events now include token, actors, allocation/payment IDs, reference, limits, expiry and refund destination as applicable. | Generated contract-event snapshots and source review |
| SR-09 | Informational | Stored administrator had no authority and the upgrade model was ambiguous. | Administrator authority is limited to future token allowlisting. The historical contract exposed no upgrade, pause or withdrawal method. The new candidate adds threshold-governed allocation pause and role rotation, requiring fresh review. | ABI/Wasm exported-function inspection |

## Residual risks requiring independent assessment

- The historical administrator compromise could allowlist a hostile token; the new candidate requires threshold approvals for token admission,
  though it cannot change existing policies or move existing funds.
- Dormant ledger entries can archive; operational TTL monitoring/restoration is
  required despite the one-year renewal target.
- The candidate can pause individual allocations with a quorum but still cannot upgrade in place. Migration after a defect remains an operational and governance risk.
- Approved requests do not reserve balance, so transaction ordering determines
  which of several individually valid requests executes first.
- Public execution/reclaim is intentional for liveness and depends on immutable
  destination/amount checks remaining correct.

No maintainer-identified critical or high finding remains unresolved in the
audit candidate. That statement is not independent assurance and cannot close
issue #4.

## New candidate changes not independently audited

The changes for issues #10, #12, #13 and #14 introduce threshold quorum checks, signer/role rotation, pending-payment epoch invalidation and an explicit allocation state machine. See `allocation-vault-threat-model.md` for adversary analysis and test mapping. **Issue #11 remains open** until an external reviewer independently examines the exact new source and compiled Wasm, remediates all high/critical findings and signs the attestation.

## Combined contract candidate (issues #15–#19)

The latest proposal adds reservation/accounting, controlled recipient replacement, frozen payment approval thresholds, timelocks and a global pause. Unlike an earlier prototype, it integrates the upstream multi-party governance, role epochs and allocation state machine. This is an implementation description, **not** an external security-review attestation. See [security design](budget-quorum-timelock-pause.md).
