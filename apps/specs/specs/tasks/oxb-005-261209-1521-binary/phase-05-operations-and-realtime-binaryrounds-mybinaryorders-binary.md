---
title: "OXB-5.5 Operations and realtime: binaryRounds, myBinaryOrders, binary.round, binary.order"
id: OXB-5.5
kind: phase
plan: OXB-5
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-5-5
blocked_by: [OXB-5.4]
specs: [BIN-16, XAP-20, XAP-21]
created: 2026-12-09
updated: "2026-12-09"
order: 5
started: "2026-12-09"
finished: "2026-12-09"
minutes: 14
---

# OXB-5.5 Operations and realtime: binaryRounds, myBinaryOrders, binary.round, binary.order

Plan: [OXB-5](./plan)

## Goal

Operations in openapi.yaml and realtime events published.

## Spec

BIN-16, XAP-20, XAP-21; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `crates/modules/binary/src/{app,http}/{binary_rounds,my_binary_orders}.rs`,
  `crates/modules/binary/src/app/publish.rs`, `crates/modules/binary/src/infra/views.rs`,
  `migrations/20261209170701_binary_member_event_seq.sql`, `crates/app/src/marketdata.rs`
- Modify: binary module (`lib.rs`, `app/mod.rs`, `advance_rounds_job.rs`, `settle_rounds.rs`,
  `place_binary_order.rs`, `infra/mod.rs`, `http/mod.rs`, `Cargo.toml`); `oxb_app` wiring
  (`adapters/binary_marketdata.rs`, `adapters/mod.rs`, `modules/binary.rs`, `service.rs`,
  `single.rs`, `run.rs`, `drivers.rs`, `lib.rs`, `Cargo.toml`); `kernel/config` (group `Market`),
  `kernel/platform` (`Deps::eventlog`), `infra/realtime/src/streams.rs` (`binary.round.<symbol>`),
  `users/src/domain/registry.rs`, `.env.example`; spec `binary.md` (BIN-24, BIN-25),
  `market-data.md` (MKD-6, MKD-20)

## Steps

1. `pnpm gen rust:operation binary binaryRounds get /binary/rounds`,
   `pnpm gen rust:operation binary myBinaryOrders get /binary/orders`,
   `pnpm gen rust:migration binary member_event_seq`.
2. Read side: `ViewRepository` (rounds, orders, the per-member `binary.order` counter), the two
   paged operations (BIN-24).
3. Realtime: `binary.round.<SYMBOL>` public stream on every round status change, `binary.order`
   with `seq` to the member on place and settle (BIN-25, XAP-21).
4. Wiring: `Deps::eventlog` (`EVENTLOG_DRIVER` memory / jetstream), `IndexLogTicks` over the index
   log replaces `NoIndexTicks`, the `marketdata` engine runs feeds → index → log, metrics,
   index candles and `index.<symbol>`; `single` builds one runtime shared by api and engines
   (MKD-6).

## Acceptance

- [x] `binaryRounds`, `myBinaryOrders` in `openapi.yaml`; `binary.round.<SYMBOL>` and
      `binary.order` sent (BIN-16, BIN-24, BIN-25)
- [x] binary rounds lock and settle on the live index in single mode (index log shared with the
      marketdata engine); index candles folded; `index.<symbol>` published (MKD-6)

## Gates

- [x] `pnpm gates:rust`; also `check:schema-names`, `check:migrations`, `check:user-data`,
      `check:enums`, `check:api:web`, web `check-types`, `lint:spec`

## Notes

- plan/oxb-5 lacked the marketdata module (`MarketdataModule::writer`) the wiring needs: merged
  origin/plan/oxb-4 into task/oxb-5-5 (conflicts were unions; the ledger adapters now pass
  `LedgerAdmin` to `LedgerModule::new`).
- Outside the binary module on purpose (the wiring of this phase): `Deps::eventlog` in
  kernel/platform, config group `Market` (`EVENTLOG_DRIVER`, `NATS_URL`, `INDEX_FEEDS`,
  `INDEX_SYMBOLS`, `INDEX_STALE_MS`, `INDEX_OUTLIER_BPS`), `binary.round.<symbol>` accepted by
  `stream_class` (class Trades: events, never conflated).
- Not done here: `candles.<symbol>.<interval>` frames are not published by the engine (the candles
  are folded; the web chart reads them over REST); the `replay` feed is not wired live (recorded
  timestamps would be stale on the wall-clock grid).
- The `binary.order` sequence is per member for binary only (`binary_member_events`); a shared
  per-member counter across private streams belongs to the realtime module later (XAP-21).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 14m: binaryRounds (public) and myBinaryOrders (paged), binary.round.<SYMBOL> public stream and binary.order with per-member seq; Deps::eventlog (EVENTLOG_DRIVER memory/jetstream), IndexLogTicks replaces NoIndexTicks, marketdata engine runs the public trade feeds compiled into oxb_infra_feeds into the index service (log, metrics, index candles, index.<symbol>), single shares one runtime; spec BIN-24, BIN-25, MKD-6
