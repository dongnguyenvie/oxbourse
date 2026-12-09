---
title: "OXB-9.13 Fix: Mirroring p99 is 414-508 ms for 1000 copiers; CPY-24 requires <= 200 ms"
id: OXB-9.13
kind: phase
plan: OXB-9
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-9-13
blocked_by: []
fixes: OXB-9.10
specs: [CPY-23, CPY-24, CPY-27]
created: 2026-12-09
updated: "2026-12-09"
order: 13
started: "2026-12-09"
finished: "2026-12-09"
minutes: 30
---

# OXB-9.13 Fix: Mirroring p99 is 414-508 ms for 1000 copiers; CPY-24 requires <= 200 ms

Plan: [OXB-9](./plan) · found by [OXB-9.10](./phase-10-benchmark-mirroring-latency-for-1000-copiers)

## Bug

- Failing test: `BENCH_DATABASE_URL=postgres://… cargo bench -p oxb_mod_copytrading --bench mirror_latency` (OXB-9.10)
- Expected: p99 lead fill → copier order ≤ 200 ms for 1 000 copiers of one portfolio (CPY-24)
- Actual: p50/p99 390/508 ms (pool 20), 324/414 ms (pool 50): two commits per copier, 2 000 per lead fill

## Files owned

- Modify: `apps/rust-api/crates/modules/copytrading/src/app/mirror.rs`, `src/app/mod.rs`, `src/infra/mirrors.rs`, `Cargo.toml` (`futures-util`), `apps/rust-api/Cargo.lock`, `benches/mirror_latency.rs` (runs the engine's batch path, `BENCH_FAILING`), `apps/specs/specs/oxbourse/copy-trading.md` (CPY-27)

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-9.10.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [x] `pnpm gates:rust`
- [x] `pnpm lint:spec` (0 duplicates)

## Notes

**Fix: copiers are worked in batches** (CPY-27 updated). The per-wallet copier tasks are replaced by a dispatcher: a woken wallet is queued once, the queue is cut into batches of 50 wallets (`BATCH`), at most half the pool (cap 16, `MAX_BATCHES`) at once, a wallet in one batch at a time so its copies stay in fill order. Per batch: one transaction locks the wallets (`FOR UPDATE SKIP LOCKED`, one statement), takes the oldest pending copy of each (one statement), sizes it, checks `copy:<walletId>` holds the margin before the `copy-margin` transfer (unchanged), and records the copies that place nothing; it commits before any order is placed. The batch's orders then go out at once (keys `copy:<leadFillKey>:<r|o>`, unchanged), and their outcomes (or retries) are written in one `UPDATE … FROM UNNEST` statement. Commits per lead fill for 1 000 copiers: 2 000 → 40.

**Isolation.** No savepoints on the fast path: a batch whose transaction fails rolls back whole and splits in halves, worked concurrently, down to the one wallet that fails, which is worked alone by the unchanged single-wallet `work()` (its error recorded on its own copy, retried up to 5 times, then `failed`) and leaves the batch for the rest of it. Each half that succeeds places its orders at once. If the batch outcome statement fails, the rows are written one by one; a row left pending is replayed idempotently by the recovery pass.

**Bench** (Docker `postgres:17-alpine`, 10-core M4 host shared with other workers; 1 000 copiers, 20 fills after 2 warm-up, place 1 ms; before = `origin/task/oxb-9-10` run back-to-back with after):

| Pool | before p50 / p99 | after p50 / p99 |
|---|---|---|
| 20 | 383 / 502 ms | 47 / 76 ms (quiet runs 41–44 / 69–73 ms) |
| 50 | 325 / 410 ms | 42 / 65 ms (quiet runs 42 / 65–70 ms) |

With `BENCH_FAILING=5` (5 copiers whose margin transfer aborts the transaction): 46 / 77 ms, every other copy `placed`, the 5 failing copies `failed`. Under heavy host load (load average 15–23) single rounds stall (the one-statement fan-out too) and p99 reaches 300–400 ms; that is the host, the p50 stays ~60 ms.


## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 30m: Copiers worked in batches of 50 (one prepare tx, orders at once, one outcome statement; failing batch splits down to the failing wallet, worked alone): commits per fill 2000 -> 40; bench p50/p99 before 383/502 (pool 20), 325/410 (pool 50); after 47/76, 42/65 ms; CPY-24 met.
