---
title: "OXB-14.4 Ledger: batch lock order in the writer and replay before the funds check"
id: OXB-14.4
kind: phase
plan: OXB-14
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-14-4
blocked_by: []
specs: [LED-20, LED-21]
created: 2026-12-09
updated: "2026-12-10"
order: 4
started: "2026-12-09"
finished: "2026-12-10"
minutes: 49
---

# OXB-14.4 Ledger: batch lock order in the writer and replay before the funds check

Plan: [OXB-14](./plan)

## Goal

The ledger-writer and member postings cannot deadlock, and a concurrent duplicate post returns the replay instead of `INSUFFICIENT_FUNDS`.

## Spec

LED-20, LED-21; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P1** `apps/rust-api/crates/modules/ledger/src/app/writer.rs:173-192` posts up to 500 events in one transaction and keeps every balance lock until commit. LED-21's id-ordered `lock_balances` holds only within one entry: a fill locks `A.locked.USDT` then `OrderDone → Release` needs `A.available.USDT`, while `place_hold` for a new order by the same member locks `available` (smaller UUID v7) then waits on `locked`. Postgres aborts one side: a 500 for the member or a rolled-back batch and a 5 s stall. The shared `fees` balance row is held for every batch, serializing writers across shards.
- **P2** `apps/rust-api/crates/modules/ledger/src/app/ledger.rs:75-99`: `domain::apply` checks funds (`:83`) before `claim_key` (`:97`). Two identical `createTransfer` calls with one key moving the whole balance: the second waits on the lock, sees 0 and answers 422 instead of 200 `replayed: true` (LED-20).

## Expected

Lock every account a writer batch touches in one global order up front (or commit per event / small batches with the fee account last), and re-check the key (`find_key`) after the locks and before the funds check.

## Files owned

- Modify: `apps/rust-api/crates/modules/ledger/src/app/{writer,ledger}.rs`, `apps/rust-api/crates/modules/ledger/src/infra/mod.rs`, `apps/specs/specs/oxbourse/ledger.md` (LED-21 batch rule)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 49m: Writer batch locks every open hold it names (hold-id order) then every balance row (account-id order) up front, BATCH_MAX 500 -> 100; post re-checks the idempotency key after its balance locks, before the funds check. LED-21/22 rewritten with the global lock order. New tests/ledger_lock_order.rs: both tests fail on the old code (40P01 deadlock; INSUFFICIENT_FUNDS) and pass now. Unrelated: 3 admin_http staff sign-in tests fail locally.
