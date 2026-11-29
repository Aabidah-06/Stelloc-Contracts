# Stelloc vault — Testnet deployment record

This file records public, reproducible Testnet releases. It must never contain
private keys, seed phrases, passwords, or production account details.

## 2026-11-29 — initial vault deployment

| Field | Value |
| --- | --- |
| Release commit | `a3e30f2be2021d0dfb424e87d6e578672434c48a` |
| Artifact SHA-256 | `75a15efe47be45b3aa0c3673ca7a586187e2c08bc1223e2b3d8df856404eb685` |
| Contract ID | [`CDCBXLMB3SEFBLAOVKCFTLXV53A2MAUDD2WQ2SHLLN5WMAY4ARRPBPRF`](https://lab.stellar.org/r/testnet/contract/CDCBXLMB3SEFBLAOVKCFTLXV53A2MAUDD2WQ2SHLLN5WMAY4ARRPBPRF) |
| Deployer/admin public key | `GB6EJKARUFK3MOVF76LFGPM26TZVH5T5AAXK6Q2PHTZADLHRCB74D5HJ` |
| Wasm upload transaction | [`5f803c4a51417d1b03c776097080666ecf65085734f5312e89ce22682f13f121`](https://stellar.expert/explorer/testnet/tx/5f803c4a51417d1b03c776097080666ecf65085734f5312e89ce22682f13f121) |
| Deployment transaction | [`5413ec79ef8ea70583e867765e8cea7c3b95f132f15b7a0e66462e3e1b5daa5e`](https://stellar.expert/explorer/testnet/tx/5413ec79ef8ea70583e867765e8cea7c3b95f132f15b7a0e66462e3e1b5daa5e) |
| Initialization transaction | [`9d95f6771e9747555af9172362af612d70fba683bd1bce95c26e0510b7225634`](https://stellar.expert/explorer/testnet/tx/9d95f6771e9747555af9172362af612d70fba683bd1bce95c26e0510b7225634) |
| UTC timestamp | `2026-11-29T21:01:53Z` |
| Verification result | Fetched Wasm SHA-256 matched the reviewed artifact. Read-only `get_allocation(1)` returned expected `AllocationNotFound` (`Contract #4`). |

Use the [Testnet deployment playbook](../testnet-deployment.md) for every
subsequent reviewed Testnet release.
