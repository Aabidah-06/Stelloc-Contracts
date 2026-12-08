# Security policy

Stelloc holds and enforces allocation policy over token balances. Treat any
authorization bypass, balance/accounting mismatch, unintended recipient,
double execution, stranded funds, or policy-event mismatch as security
sensitive.

## Report privately

Use GitHub's **Report a vulnerability** flow for this repository:

<https://github.com/Stellocation/Stelloc-Contracts/security/advisories/new>

Do not open a public issue for an unpatched vulnerability. Include affected
commit/contract ID, impact, reproduction steps and any suggested remediation.
Do not include private keys, seed phrases, production credentials or real user
data.

The Stellocation maintainer will acknowledge a complete report, reproduce it,
assign severity, and coordinate a fix and disclosure. There is currently no
paid bug bounty; do not test against Mainnet or move funds you do not own.

## Supported security target

The previously frozen candidate identified in
[`docs/security/review-scope.md`](docs/security/review-scope.md) is a historical audit target; it does **not** cover the new multi-party governance and lifecycle source. Review the [new audit gate](docs/security/independent-audit-gate.md) and [threat model](docs/security/allocation-vault-threat-model.md). Existing Testnet deployments are demonstrations and must not
be treated as production contracts.

Issue #4 remains the Mainnet-blocking gate until a genuinely independent
reviewer signs a report with no unresolved critical or high findings.

## Current contributor candidate (#15–#19)

The pending reservation, recipient update, quorum-approval, timelock and global-pause changes are not part of the previously frozen reviewed artifact. Treat them as an unaudited Testnet candidate until CI, integration testing, independent audit, and a new final Wasm/source digest are complete. See [security design](docs/security/budget-quorum-timelock-pause.md).
