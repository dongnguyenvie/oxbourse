---
title: OXB-3.4 Ledger idempotency keys and the ledger-writer batch consumer of engine events
id: OXB-3.4
kind: phase
plan: OXB-3
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-3-4
blocked_by: [OXB-3.3, OXB-2.9]
specs: [LED-20, LED-21]
created: 2026-12-09
updated: "2026-12-09"
order: 4
started: "2026-12-09"
finished: "2026-12-09"
minutes: 6
---

# OXB-3.4 Ledger idempotency keys and the ledger-writer batch consumer of engine events

Plan: [OXB-3](./plan)

## Goal

Repeats return the first entry, conflicting payloads fail, and engine events post in batches of up to 500.

## Spec

LED-20, LED-21; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/migrations/20261209170002_ledger_idempotency_and_writer.sql`, `apps/rust-api/crates/modules/ledger/src/app/writer.rs`
- Modify: `apps/rust-api/crates/modules/ledger/` (Cargo.toml, app/mod.rs, app/ledger.rs, domain/mod.rs, infra/mod.rs), `apps/rust-api/crates/modules/ledger_port/src/lib.rs` (`PostedEntry.replayed`), `apps/rust-api/crates/kernel/core/src/codes.rs` and `packages/core/src/constants/error-code.constant.ts` (`IDEMPOTENCY_CONFLICT`), `apps/rust-api/Cargo.lock`, `apps/specs/specs/oxbourse/ledger.md` (LED-22)

## Steps

1. `pnpm gen rust:migration ledger idempotency_and_writer`: `ledger_idempotency_keys` (book, key → fingerprint, first entry) and `ledger_writer_cursors`.
2. `Ledger::post`: one book per entry, fingerprint, replay or `IDEMPOTENCY_CONFLICT`, key claimed under the balance locks; `place_hold` replay returns the first hold.
3. `LedgerWriter` + `EventDecoder`: read after the cursor, batches of up to 500 events per transaction with the cursor, keys `<engine>:<shard>:<seq>`, stop on a refused event.

## Acceptance

- [x] A repeated key with the same payload returns the first entry and writes nothing; another payload → 409 `IDEMPOTENCY_CONFLICT` (LED-20).
- [x] The writer posts ≤ 500 events per transaction with its cursor, keyed per LED-20, and never skips a refused event (LED-21, LED-22).

## Gates

- [x] `pnpm gates:rust`

## Notes

- Not wired into a binary: the `ledger_writer` bin / single-mode task and the engine decoders come with the engine plans (EXC-20). No engine payload format exists yet, so decoders are a trait.
- Shared files touched outside the ledger module: `codes.rs`, `error-code.constant.ts`, `ledger_port` (`PostedEntry.replayed`).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 6m: ledger_idempotency_keys (book+key, fingerprint, 409 IDEMPOTENCY_CONFLICT, hold replay), LedgerWriter + EventDecoder (500-event batches with cursor, <engine>:<shard>:<seq> keys), LED-22
