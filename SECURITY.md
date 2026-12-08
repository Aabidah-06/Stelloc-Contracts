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

Only the audit candidate identified in
[`docs/security/review-scope.md`](docs/security/review-scope.md) is in scope for
Mainnet review. Existing Testnet deployments are demonstrations and must not
be treated as production contracts.

Issue #4 remains the Mainnet-blocking gate until a genuinely independent
reviewer signs a report with no unresolved critical or high findings.

## Current unreviewed security candidate

Issues #15–#19 modify allocation accounting, approval quorum, recipient rules, privileged timelocks and emergency pause. The frozen review scope/digest belong to an older candidate and **do not cover these changes**. Treat this source as Testnet evaluation only pending a fresh independent audit of its final commit and Wasm. Review [the design and threat-boundary notes](docs/security/budget-quorum-timelock-pause.md).
