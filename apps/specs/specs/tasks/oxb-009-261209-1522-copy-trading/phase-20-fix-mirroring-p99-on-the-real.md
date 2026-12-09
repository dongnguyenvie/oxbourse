---
title: "OXB-9.20 Fix: Mirroring p99 on the real ledger adapter misses CPY-24; bench seed broken"
id: OXB-9.20
kind: phase
plan: OXB-9
status: done
area: rust
model: opus
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-9-20
blocked_by: []
fixes: OXB-9.11
specs: [CPY-1, CPY-20, CPY-30]
created: 2026-12-10
updated: "2026-12-10"
order: 20
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-9.20 Fix: Mirroring p99 on the real ledger adapter misses CPY-24; bench seed broken

Plan: [OXB-9](./plan) · found by [OXB-9.11](./phase-11-test-mirroring-idempotency-isolation-profit-share)

## Bug

- Failing test: crates/app/tests/copytrading_latency.rs p99_fill_to_order_for_1000_copiers (cargo test --release -p oxb_app --test copytrading_latency -- --ignored)
- Expected: p99 lead fill to copier order recorded <= 200 ms for 1000 copiers with the real ledger; the bench runs
- Actual: With the real futures-side adapter (CopytradingMirror: ledger reads, copy-margin transfers, sweeps) mirroring one fill to 1000 copiers has p99 about 1.36 s in release (p50 0.73 s) on a local Postgres, against CPY-24's 200 ms; the CPY-24 bench passes (p99 29 ms) only because it answers balance, free, funds and sweep from memory, and it no longer runs as committed: its copy_wallets seed omits the NOT NULL profit_share_bps (23502). Each copy opens separate transactions for balance() and free() (CopytradingMirror::ledger_balance) and one more for sweep() after the copy: p99 1355 ms (release), 1163 ms (debug); bench panics on the wallets seed

## Files owned

- Modify: `apps/rust-api/crates/modules/copytrading/src/app/mirror.rs`, `apps/rust-api/crates/modules/copytrading/src/app/mod.rs`, `apps/rust-api/crates/app/src/adapters/copytrading_mirror.rs`, `apps/rust-api/crates/modules/ledger/src/app/ledger.rs`, `apps/rust-api/crates/modules/ledger/src/infra/mod.rs`, `apps/specs/specs/oxbourse/copy-trading.md` (CPY-24, CPY-27), `apps/specs/specs/oxbourse/ledger.md` (LED-21)
- Move: the CPY-24 bench `crates/modules/copytrading/benches/mirror_latency.rs` → `crates/app/benches/mirror_latency.rs` (on the real ledger adapter)
- Harness (trait change only): `apps/rust-api/crates/app/tests/copytrading_common/mod.rs` `TestVenue` implements the new `MirrorVenue::money` / `fund` / `sweep`

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-9.11.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [x] `pnpm gates:rust`, `pnpm lint:spec` (0 duplicates)
- [x] On Postgres 17 (fsync off, pool 20): `cargo test -p oxb_mod_copytrading -p oxb_mod_ledger`; `oxb_app` tests `copytrading_flows`, `copytrading_http`, `copytrading_latency`, `run`, `ledger_http`

## Notes

- Found by OXB-9.11. Run: `TEST_DATABASE_URL=<migrated db> cargo test --release -p oxb_app --test copytrading_latency p99_fill_to_order_for_1000_copiers -- --ignored`; un-ignore the tests that name only fixes now done. (also needs OXB-9.15 and OXB-9.17; local Postgres 17 with fsync off, pool 20, M4). The bench gave p99 29.3 ms locally once its seed listed `profit_share_bps`.

- Fix: a batch reads its wallets' money in one call (`MirrorVenue::money`: one ledger statement for every wallet's `copy:<walletId>`, futures available and locked, one for the positions, on the batch transaction), sizes each copy without I/O, moves all the margins in one `MirrorVenue::fund` (accounts found in one statement, entries posted with the new `Ledger::post_many`: one lock of the balance rows, entries, postings, keys and balances in a few statements, LED-21), and sweeps the batch in one transaction (`MirrorVenue::sweep`, one per wallet when it fails). Each symbol is read once per batch. `balance` / `free` read the ledger in one statement on the pool and open no account (no transaction). Ordering per copier is unchanged (one copy per wallet per batch, oldest first).
- Result (M4, other workers loading the machine): `copytrading_latency` release p50 31.6 ms, p99 53.4 ms (was p99 1.47 s); debug p99 about 120 ms. Bench `BENCH_DATABASE_URL=… cargo bench -p oxb_app --bench mirror_latency`: p99 71 to 113 ms; with `BENCH_FAILING=5` p99 118 ms, isolation holds. The bench seed lists `profit_share_bps`, funds each `copy:<walletId>` with 100 USDT from a faucet account, alternates open and close fills, and checks every wallet ends with its 100 USDT.
- Un-ignored `p99_fill_to_order_for_1000_copiers` (its other ids OXB-9.15, OXB-9.17 are fixed on `task/oxb-9-15`, merged here).

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: batched money reads, one ledger post_many per batch, batched sweep; bench moved to oxb_app on the real ledger, seed fixed; release p99 53 ms (was 1.47 s)
