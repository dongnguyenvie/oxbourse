---
title: "OXB-9.11 Test: mirroring idempotency, isolation, profit-share property tests"
id: OXB-9.11
kind: phase
plan: OXB-9
status: done
area: test
model: opus
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-9-11
blocked_by: [OXB-9.1, OXB-9.2, OXB-9.3, OXB-9.4, OXB-9.5, OXB-9.6, OXB-9.7, OXB-9.8, OXB-9.9, OXB-9.10, OXB-9.15, OXB-9.16, OXB-9.17, OXB-9.18, OXB-9.19, OXB-9.20, OXB-9.21, OXB-9.22]
specs: [CPY-32, CPY-22, CPY-23]
created: 2026-12-09
updated: "2026-12-10"
order: 11
started: "2026-12-10"
rerun: yes
minutes: 0
finished: "2026-12-10"
---

# OXB-9.11 Test: mirroring idempotency, isolation, profit-share property tests

Plan: [OXB-9](./plan)

## Goal

Suites for copy trading on futures (plan OXB-9) on Postgres and in the domain: lead applications and
moderation, copy wallets, the mirroring engine, profit share with its high-water mark, stats and the
leaderboard, the lead portfolio desk, the copier reads, the admin console operations, and the ledger
kept balanced across every flow. Real bugs are filed as fix phases and their tests left ignored,
naming the fix.

## Spec

CPY-32, CPY-22, CPY-23, and CPY-5..7, 15..18, 24, 26..28, 33, 34, 42..45, 51..53, 70..76. CPY-32 now
states the bound the property proves (the peak cumulative net profit at a settlement) (ENG-531).

## Files owned

- Create: `apps/rust-api/crates/app/tests/copytrading_common/mod.rs`,
  `apps/rust-api/crates/app/tests/copytrading_flows.rs`,
  `apps/rust-api/crates/app/tests/copytrading_http.rs`,
  `apps/rust-api/crates/app/tests/copytrading_latency.rs`
- Modify: `apps/rust-api/crates/modules/copytrading/src/domain/{mirror,profit_share,lead_desk}.rs`
  (unit and property tests), `apps/rust-api/crates/modules/copytrading/Cargo.toml` (proptest
  dev-dependency) and `apps/rust-api/Cargo.lock`, the `test ticket` stubs of
  `crates/modules/copytrading/src/{lib.rs,app,http}` (replaced by pointers to the suites),
  `apps/specs/specs/oxbourse/copy-trading.md` (CPY-32)

## Steps

1. Domain: sizing per mode, lot rounding, min notional, reductions, TP/SL, slippage cap, max loss
   (`domain/mirror.rs`); the high-water mark property with proptest (CPY-32,
   `domain/profit_share.rs`); the withdrawal limit (CPY-71, `domain/lead_desk.rs`).
2. `copytrading_common`: the real router and real adapters with a settable clock; a test venue that
   keeps the real ledger moves and fills orders from memory; `assert_ledger_balanced` (LED-3, LED-5,
   no account below zero, the test's accounts a closed system).
3. `copytrading_flows.rs`: mirroring (fixed ratio and amount, reductions, margin out and back),
   idempotency (CPY-22), skips and the slippage cap (CPY-21, CPY-74), batches of 50 and failure
   isolation (CPY-23, CPY-27), controls and the max loss stop (CPY-13), the profit share and detach
   (CPY-30..34), the stats job (CPY-8) and the portfolio account as their source (CPY-73).
4. `copytrading_http.rs`: applications and their review with `exchange:copy_write` and the audit
   rows, portfolio moderation, settings, the copy wallet lifecycle and the follow limit, the lead
   desk (transfers, withdrawal limit, reads, suspended), the leaderboard and lead trader page.
5. `copytrading_latency.rs`: CPY-24 on Postgres with the real ledger adapter (release build).

## Acceptance

- [x] Domain tests pass (`cargo test -p oxb_mod_copytrading`), CPY-32 property included.
- [x] Every suite test passes on Postgres with the six fixes applied locally (the three code patches,
      the ledger check widened); without them the tests that need a fix are ignored naming it, and
      the others pass.
- [ ] OXB-9.15..OXB-9.20 done, their tests un-ignored and passing.

## Gates

- [x] `pnpm gates:rust`, `pnpm gates:web`, `pnpm gates:infra`, `cargo test --workspace`,
      `pnpm lint:spec`, `pnpm format:check`

## Notes

- Run: `TEST_DATABASE_URL=postgres://… cargo test -p oxb_app --test copytrading_flows --test
  copytrading_http` (a database migrated by `oxb_bin_cli migrate up`); the tests of one binary run
  one at a time (the daily settlement, stats job and housekeeping act on every wallet); the latency
  test: `cargo test --release -p oxb_app --test copytrading_latency -- --ignored`.
- Bugs filed: OXB-9.15 (`copy:<walletId>` violates `ledger_accounts_system_name`: every follow
  500), OXB-9.16 (a new follow blocks on its own uncommitted ledger account), OXB-9.17 (the fan-out
  INSERT misses `slippage_bps`: no copy is ever written), OXB-9.18 (the stats job binds
  `NaiveDate::MIN`), OXB-9.19 (stats read the lead's personal account, CPY-73), OXB-9.20 (p99
  1.36 s on the real ledger adapter against CPY-24's 200 ms; the bench seed misses
  `profit_share_bps`), OXB-9.21 (the fan-out pass runs every portfolio at once and starves the pool: `/readyz` 503 with about 160 portfolios, so `run_boots_and_shuts_down` fails on a database the suites filled; it passes on a fresh one). With the first four fixed, the copy-trading flows above pass.
- Not covered here: placing, cancelling and closing desk orders through a matching shard (the
  futures suites cover the order path; the desk tests check the 404s, the suspended refusal,
  `ORDER_NOT_OPEN`, leverage on the portfolio's account and the empty reads).

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → blocked (Dong Nguyen): waiting for OXB-9.15
- 2026-12-10 waiting for OXB-9.16 too
- 2026-12-10 waiting for OXB-9.17 too
- 2026-12-10 waiting for OXB-9.18 too
- 2026-12-10 waiting for OXB-9.19 too
- 2026-12-10 waiting for OXB-9.20 too
- 2026-12-10 waiting for OXB-9.21 too
- 2026-12-10 blocked → done (Dong Nguyen): suites written; 7 real bugs filed as OXB-9.15..9.21, their tests ignored naming the fix; rerun after the fixes
- 2026-12-10 done → blocked (Dong Nguyen): waiting for OXB-9.22
- 2026-12-10 blocked → done (Dong Nguyen): shutdown with batches in flight covered after OXB-9.22
