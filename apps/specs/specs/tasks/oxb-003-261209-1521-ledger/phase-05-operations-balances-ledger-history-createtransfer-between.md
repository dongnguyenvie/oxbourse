---
title: "OXB-3.5 Operations: balances, ledger history, createTransfer between own wallets"
id: OXB-3.5
kind: phase
plan: OXB-3
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-3-5
blocked_by: [OXB-3.3, OXB-3.4]
specs: [LED-30, XAP-1, XAP-2]
created: 2026-12-09
updated: "2026-12-09"
order: 5
started: "2026-12-09"
finished: "2026-12-09"
minutes: 11
---

# OXB-3.5 Operations: balances, ledger history, createTransfer between own wallets

Plan: [OXB-3](./plan)

## Goal

Native REST operations with pages and idempotency headers, in openapi.yaml.

## Spec

LED-30, XAP-1, XAP-2; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/modules/ledger/src/{app,http}/{list_balances,list_ledger_entries,create_transfer}.rs`, `http/schemas.rs`, `infra/history.rs`
- Modify: ledger `app/mod.rs`, `http/mod.rs`, `infra/mod.rs`, `lib.rs`; `apps/specs/specs/oxbourse/ledger.md` (LED-32..34)

## Steps

1. `pnpm gen rust:operation ledger` for listBalances, listLedgerEntries, createTransfer; fill use cases, DTOs and the keyset queries; `UseCases` gets the `Ledger` and the guards (member session).
2. Spec LED-32..34.

## Acceptance

- [x] GET /v1/ledger/balances and /v1/ledger/entries are pages `{ data, pageInfo }`; POST /v1/ledger/transfers needs `Idempotency-Key` and posts one transfer entry; all in openapi.yaml, tag ledger.

## Gates

- [x] gates:rust pieces: cargo fmt, clippy, typecheck, check:structure, schema-names, enums, lint:names, format:check, `pnpm generate`, check:generated pass; check:lint-profile fails on modules/ledger and ledger_port (OXB-3.3, not touched here); check:deny needs cargo-deny, not installed on this machine.

## Notes

- The body takes `assetId` (uuid), not an asset code: the assets module (OXB-3.2) is not in this branch and ledger may not read another module's tables (ENG-581). A code to id lookup belongs to the web phase or an assets port.
- The futures margin limit of LED-30 (RSK-12) is not enforced: the risk and futures phases own margin. Stated in LED-34.
- Realtime `transfers` / `balances` private streams (XAP-20) are not published here.
- Wallet type, book and entry kind are DTO-local schema enums (LedgerWalletType, LedgerBook, LedgerEntryKind); packages/core enums for the web phase (OXB-3.8) are outside this ticket's files.
- check:lint-profile (modules/ledger, modules/ledger_port) fails from OXB-3.3; the fix is in those crates' Cargo.toml and lib.rs.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 11m: listBalances, listLedgerEntries (keyset pages) and createTransfer (Idempotency-Key, one transfer entry) in module ledger, spec LED-32..34
