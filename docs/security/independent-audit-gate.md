# Independent Soroban audit engagement and Mainnet NO-GO gate — issue #11

**Status: NOT COMPLETE. No independent review or signed attestation has been obtained for the new governance/lifecycle candidate.** This document prepares the evidence and an enforceable release process; it does not constitute an audit. Do not close issue #11 until all external acceptance criteria below are met.

## Scope and procurement

1. Select an independent qualified Soroban/Rust security reviewer with demonstrable contract-audit experience. Record the reviewer identity, contact, qualifications and engagement agreement **outside secrets-bearing files**.
2. Record an independence declaration: no authorship of the reviewed code; disclose employment, financial ties, code contributions and conflicts. A maintainer self-review, automated scanner or LLM is not independent.
3. Freeze an immutable candidate commit *after* the governance changes, `Cargo.lock`, documented ABI changes and tests are finalized. Produce a clean, reproducible Wasm build. Record both source SHA and independent SHA-256 of the exact Wasm binary.
4. Reviewer examines source, compiled Wasm/exposed functions, token interactions, signer authorization trees, new quorum paths, role rotation, per-payment epoch invalidation, state transitions, funds recovery, TTL/archive behavior, regression tests, deployment and integration assumptions.
5. Require a written findings table: ID, severity, exploitability, affected component, reproduction references (sensitive details may be private), remediation commit, retest evidence, residual risk and deployment opinion.
6. Resolve and retest **all critical and high findings**. Rebuild Wasm after every implementation change. Refresh and re-sign the review target if source or dependencies changed. Explicitly document accepted medium/low findings and compensating controls.
7. Obtain the reviewer's independently verifiable signature or signed attestation identifying the exact audited commit and final Wasm SHA-256. Record the publication link or immutable artifact ID and independent reviewer confirmation.
8. Only then update `release/manifest.json` with the reviewed source/Wasm digest and make a separate maintainer-controlled Mainnet gate decision with the second-person release approval required by `docs/mainnet-deployment.md`.

## Mandatory audit report record

| Field | Required value |
| --- | --- |
| Reviewer / firm | **PENDING** |
| Independence declaration | **PENDING** |
| Signed scope and dates | **PENDING** |
| Final source commit | **PENDING (do not reuse historical pinned manifest)** |
| Reproduced Wasm SHA-256 | **PENDING** |
| Review coverage / exclusions | **PENDING** |
| Critical + high findings and retests | **PENDING** |
| Signed final audit report and verification | **PENDING** |
| Security gate decision | **NO-GO** |

The existing `docs/security/independent-review-report-template.md` refers to a previous frozen candidate. Use it as a format only; its historical source commit and digest **must not** be represented as the digest of this implementation.

## Release acceptance rule

**Fail closed:** missing external reviewer; undeclared conflict; review scope gaps; unresolved critical/high findings; changed source or Wasm after attestation; invalid signature; incomplete deployment proof; or unavailable independent release approver means **NO-GO**. A successful PR CI run is not a security audit. Do not auto-generate or self-sign a fake reviewer attestation. No contract funds or Mainnet traffic should be cut over by this contribution alone.

## Integration work before Mainnet

The contract ABI gains `configure_governance`, signer-set/threshold inputs, `set_token_allowed(..., approvals)`, `rotate_governance`, `rotate_allocation_roles`, pause/resume, status-sync and close methods. Frontend and backend transaction builders/indexers require a coordinated upgrade to understand the new arguments and event schema. Existing deployed vaults do not inherit these controls; deploying new Wasm requires a separate reviewed migration/contract-ID cutover plan.

## Machine-enforced Mainnet attestation check

The Mainnet release verifier runs `scripts/verify-audit-attestation.ps1` after checking source and Wasm. It fails closed unless **both** `release/independent-audit-attestation.json` and its detached OpenPGP signature `release/independent-audit-attestation.json.asc` exist. The validator requires an explicit independent reviewer identity and declaration, matching manifest source commit and Wasm SHA-256, zero unresolved critical/high findings, an HTTPS report URL, and a valid OpenPGP signature from the declared fingerprint.

The attestation JSON shape is:

```json
{
  "source_commit": "<FULL_REVIEWED_SOURCE_SHA>",
  "wasm_sha256": "<LOWERCASE_FINAL_WASM_SHA256>",
  "reviewer": "<INDEPENDENT_REVIEWER_NAME_OR_FIRM>",
  "reviewer_public_key_fingerprint": "<FINGERPRINT_VERIFIED_OUT_OF_BAND>",
  "independence_declared": true,
  "unresolved_critical": 0,
  "unresolved_high": 0,
  "report_url": "https://example.org/final-signed-audit-report"
}
```

**This is an illustrative schema, not a completed attestation.** The reviewer signs the exact JSON bytes with an external private key and the release operator verifies the fingerprint directly with the reviewer. A syntactically valid, self-signed or colluding review does **not** satisfy independence; the human Mainnet gate is still required. Keep all private keys and non-public findings outside GitHub. No attestation files are supplied in this PR, so the Mainnet gate is currently **NO-GO**.
