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

## 2026-12-06 — reproducible Mainnet rehearsal

This clean-environment rehearsal deployed the current reviewed artifact and
stopped before any application cutover. It moved no tokens. The deployment
identity is Testnet-only and its secret remains in the operating-system secure
store.

| Field | Value |
| --- | --- |
| Contract source commit | `5317a329a7c20f6d8e0447b94275b44d081a2f45` |
| Rust / Stellar CLI / Soroban SDK | `1.100.1` / `30.0.1` / `29.0.1` |
| Artifact SHA-256 | `9ee32b8328486c85d10c497b082502c39f321c8915272d6a2ce3a393a00d88b9` |
| Contract ID | [`CDSVXKRXTOEN7AMWKFNF75DCU2K7T5OUFJM5SOWNDDRHCRI27UHCQOBP`](https://lab.stellar.org/r/testnet/contract/CDSVXKRXTOEN7AMWKFNF75DCU2K7T5OUFJM5SOWNDDRHCRI27UHCQOBP) |
| Testnet deployer/admin public key | `GCIWLV3KW5AOVCURQCL3UUSAAQRBP2ZHMRGHCA3OS2TVXCUW6JEDDY7L` |
| Friendbot funding transaction | [`24556f83d813a1a420b8705b67ea560224cb7330d6c0bc160f01db175613a126`](https://stellar.expert/explorer/testnet/tx/24556f83d813a1a420b8705b67ea560224cb7330d6c0bc160f01db175613a126) |
| Wasm upload transaction | [`bf15cb7cc599faa794452c2bd6217745f72c4369a6215c785c80b18332f2bcd9`](https://stellar.expert/explorer/testnet/tx/bf15cb7cc599faa794452c2bd6217745f72c4369a6215c785c80b18332f2bcd9), ledger `6098569`, `2026-12-06T00:21:33Z` |
| Deployment transaction | [`7bd63387c1b072f5251828a1be134f001bb8b5b2c855e56b84596effe1593bbc`](https://stellar.expert/explorer/testnet/tx/7bd63387c1b072f5251828a1be134f001bb8b5b2c855e56b84596effe1593bbc), ledger `6098571`, `2026-12-06T00:21:43Z` |
| Initialization transaction | [`0cf84cd1e6ba688b3e01155c5ea83d66af0d8958612793198fd0e01b4c8a371d`](https://stellar.expert/explorer/testnet/tx/0cf84cd1e6ba688b3e01155c5ea83d66af0d8958612793198fd0e01b4c8a371d), ledger `6098575`, `2026-12-06T00:22:03Z` |
| Zero-balance allocation transaction | [`bc76f5dcaf41ffeee314a18b8a1166eb4331c86e75cfcccb446f36b1a1618554`](https://stellar.expert/explorer/testnet/tx/bc76f5dcaf41ffeee314a18b8a1166eb4331c86e75cfcccb446f36b1a1618554), ledger `6098623`, `2026-12-06T00:26:03Z` |
| Event evidence | `AllocationCreated`, event ID `0026193386335653888-0000000000`, allocation `1` |

Verification results:

- Fetching the live contract Wasm produced SHA-256
  `9ee32b8328486c85d10c497b082502c39f321c8915272d6a2ce3a393a00d88b9`,
  exactly matching the locally reviewed release artifact.
- Before state creation, simulated `get_allocation(1)` returned expected
  `AllocationNotFound` (`Contract #4`).
- A signed zero-balance allocation was created without transferring tokens.
  Its readback matched owner, independent approver, native-asset contract,
  limit, expiry and allowlisted recipient fields.
- The contract event query returned the matching `AllocationCreated` event at
  ledger `6098623`.

**Decision:** rehearsal **PASS**; Mainnet/application cutover **NO-GO by
design**. The contract stayed isolated on Testnet. If any verification had
failed, the abort path was to retain the prior Testnet contract
`CDCBXLMB3SEFBLAOVKCFTLXV53A2MAUDD2WQ2SHLLN5WMAY4ARRPBPRF` in application
configuration and move no balances or approvals.
