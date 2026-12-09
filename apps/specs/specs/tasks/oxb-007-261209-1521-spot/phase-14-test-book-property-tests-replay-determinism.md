---
title: "OXB-7.14 Test: book property tests, replay determinism, compat contract with a ccxt client"
id: OXB-7.14
kind: phase
plan: OXB-7
status: done
area: test
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-14
blocked_by: [OXB-7.1, OXB-7.2, OXB-7.3, OXB-7.4, OXB-7.5, OXB-7.6, OXB-7.7, OXB-7.8, OXB-7.9, OXB-7.10, OXB-7.11, OXB-7.12, OXB-7.13, OXB-7.17, OXB-7.18, OXB-7.19]
specs: [SPT-20, SPT-21, XAP-32]
created: 2026-12-09
updated: "2026-12-09"
order: 14
started: "2026-12-09"
rerun: yes
minutes: 30
finished: "2026-12-09"
---

# OXB-7.14 Test: book property tests, replay determinism, compat contract with a ccxt client

Plan: [OXB-7](./plan)

## Goal

Suites pass.

## Spec

SPT-20, SPT-21, XAP-32; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `apps/rust-api/crates/engines/matching/tests/common/mod.rs` (seeded generator),
  `tests/book_properties.rs` (SPT-21), `tests/replay_determinism.rs` (SPT-20, SPT-23..25);
  `apps/rust-api/crates/app/tests/matching_service.rs` (threaded shard against `Shard`),
  `crates/app/tests/spot_ledger.rs` (decoder, holds released = filled + cancelled);
  `apps/rust-api/crates/app/examples/compat_contract_server.rs`; `packages/compat-contract/`
  (XAP-32 ccxt suite, dev-only, `ccxt` 4.5.93).
- Modify: the ignored stubs these replace (`crates/app/src/matching/ledger.rs`, compat `mod.rs`,
  `public.rs`, `stream.rs`); SPT-20, SPT-21, XAP-32 (where the suites live); `pnpm-lock.yaml`.

## Steps

1. Engine: `cargo test -p oxb_engine_matching --test book_properties --test replay_determinism`
   (`OXB_PROP_SEEDS`, `OXB_REPLAY_COMMANDS`; default 24 seeds and 1 M commands, about 45 s in
   debug).
2. Service and ledger-writer: `cargo test -p oxb_app --test matching_service --test spot_ledger`
   (memory log, no database).
3. Compat: `TEST_DATABASE_URL=… pnpm --filter @repo/compat-contract test:contract`.

## Acceptance

- [x] SPT-21: after every command of seeded random streams (4 specs, all order types, cancels,
      cancel-all, duplicates, self-trades) the book is never crossed, levels add up, Σ filled ≤
      size, trades at the maker's price within the taker's limit or market cap, filled +
      cancelled (or resting) = size, a buy never spends past its hold, price-time order, no self
      trade, fees rounded up in the received asset, SPT-7 event grammar. 300 seeds run clean.
- [x] SPT-20: 1 M records (opens, three books, unknown symbol, invalid spec, malformed bytes)
      through the codec; restarts from 14 snapshots give byte-identical event records and books.
- [x] SPT-23..26: `run_shard` publishes the reference's bytes, snapshots at every multiple and at
      stop, restarts from an older snapshot verifying what is published, stops on `Diverged` and
      `SnapshotAhead`; `engine_busy` follows the lag.
- [x] SPT-27 / LED-13: trade entries balance per asset; every hold is captured at most to its
      amount and released once with held = captured + released; across a run held = credited +
      fees + released + still held.
- [ ] XAP-32: 9 of 12 contract cases pass; 3 fail on the bugs OXB-7.17, OXB-7.18, OXB-7.19.

## Gates

- [x] `pnpm gates:rust`, `pnpm format:check`, `pnpm lint:spec` (0 duplicates), `pnpm check:docs`,
      `pnpm task check`.

## Notes

- Bugs filed: OXB-7.17 (seeded BTCUSDT: tick 0.01 × step 0.00001 over USDT scale 6 is 0.1 quote
  minor unit, every order 500), OXB-7.18 (ccxt reads -1013 / -2010 by message text and HTTP 403
  as its firewall), OXB-7.19 (XAP-32 vs XAP-35: the ccxt client creates listen keys unsigned).
  The trading flows run on ETHUSDT until OXB-7.17 is fixed.
- Positions (XAP-32) belong to the futures plan; not covered.
- ccxt's class of the layout also loads margin pairs from the real exchange host, signed with
  the configured key: the subclass points every host of the class at the test server and turns
  `fetchMargins` off, so no request leaves it.
- The suite needs a fresh database per run (the memory event log starts empty while projections
  and cursors persist): the example server creates `oxb_compat_<uuid>` and drops it on exit.
- Not covered here, left as the generators' ignored stubs: unit and http stubs of the spot module
  (OXB-7.5), apikeys (OXB-7.7), mm-bot (OXB-7.12).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → blocked (Dong Nguyen): waiting for OXB-7.17
- 2026-12-09 waiting for OXB-7.18 too
- 2026-12-09 waiting for OXB-7.19 too
- 2026-12-09 blocked → done (Dong Nguyen): ccxt contract 12/12 after OXB-7.17..19; error assertions check class and code
