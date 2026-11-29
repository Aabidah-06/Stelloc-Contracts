# Stelloc Contracts

Soroban smart contracts that enforce purpose-bound organizational spending on
Stellar. Funds are held by the vault contract and accounted for in named
allocations such as `education`, `healthcare`, or `payroll`.

An allocation has its own token balance, authorised recipient list, expiry,
payment limit, owner, and independent approver. A payment cannot settle until
the contract verifies those restrictions and the designated approver authorises
the exact request.

## MVP lifecycle

1. An owner creates an allocation and deposits a Stellar token into the vault.
2. The owner requests a payment to an approved recipient.
3. The allocation's approver approves that exact request.
4. Anyone may execute the approved request; the vault transfers the token and
   creates an immutable event trail.

This repository is the authority for allocation balances and payment rules.
The backend indexes events and supplies application data; the frontend creates
and signs user transactions. Neither can bypass the contract's rules.

## Local development

```sh
cargo test
```

The project targets Soroban SDK 29. Deployments will initially use Stellar
Testnet and test-token contracts only. Never use production treasury keys for
development.
