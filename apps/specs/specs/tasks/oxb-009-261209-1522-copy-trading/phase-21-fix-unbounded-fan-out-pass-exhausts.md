---
title: "OXB-9.21 Fix: Unbounded fan-out pass exhausts the pool with many portfolios"
id: OXB-9.21
kind: phase
plan: OXB-9
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-9-20
blocked_by: []
fixes: OXB-9.11
specs: [CPY-1, CPY-20, CPY-30]
created: 2026-12-10
updated: "2026-12-10"
order: 21
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-9.21 Fix: Unbounded fan-out pass exhausts the pool with many portfolios

Plan: [OXB-9](./plan) · found by [OXB-9.11](./phase-11-test-mirroring-idempotency-isolation-profit-share)

## Bug

- Failing test: crates/app/tests/run.rs run_boots_and_shuts_down on a database holding 160 copy_lead_portfolios rows
- Expected: /readyz 200; the fan-out runs at most a bounded number of portfolios at once (CPY-25 shards by portfolio)
- Actual: With about 160 lead portfolios the API stops being ready: MirrorEngine::fan_out_pass spawns one task per mirrored portfolio every 50 ms, all at once (no bound), each opening a transaction, so the pool (20) is exhausted and /readyz answers 503 not ready (and other requests wait for a connection). On a fresh migrated database the same test passes: /readyz 503 TEMPORARILY_UNAVAILABLE

## Files owned

- Modify: `apps/rust-api/crates/modules/copytrading/src/app/mirror.rs` (`fan_out_pass`, `MAX_FAN_OUTS`), `apps/specs/specs/oxbourse/copy-trading.md` (CPY-25)

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-9.11.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [x] `pnpm gates:rust`, `pnpm lint:spec`
- [x] `cargo test -p oxb_app --test run` on a migrated database with 160 extra `copy_lead_portfolios` rows: passes (with the old unbounded pass the same database answers /readyz 503)

## Notes

- Found by OXB-9.11 running `cargo test --workspace` on its suite database. Reproduce: a fresh migrated database, `INSERT INTO copy_lead_portfolios (id, member_id, nickname) SELECT gen_random_uuid(), gen_random_uuid(), 'p' || substr(md5(random()::text), 1, 12) FROM generate_series(1, 160)`, then `TEST_DATABASE_URL=… cargo test -p oxb_app --test run`.

- Fix: `MirrorEngine::fan_out_pass` works the portfolios through `for_each_concurrent` with at most a quarter of the pool (at most `MAX_FAN_OUTS` = 8) at once instead of one task per portfolio all at once; spec CPY-25 says so. Done in the OXB-9.20 worktree (branch `task/oxb-9-20`).

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: fan-out pass bounded to a quarter of the pool (max 8 portfolios at once); /readyz 200 with 160 portfolios
