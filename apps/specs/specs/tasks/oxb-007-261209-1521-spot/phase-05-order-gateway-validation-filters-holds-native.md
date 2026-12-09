---
title: "OXB-7.5 Order gateway: validation filters, holds, native order operations"
id: OXB-7.5
kind: phase
plan: OXB-7
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-5
blocked_by: [OXB-7.3, OXB-3.3]
specs: [SPT-3, SPT-8, SPT-9, SPT-10, SPT-11, SPT-12, SPT-13, SPT-14, XAP-2, XAP-5]
created: 2026-12-09
updated: "2026-12-09"
order: 5
started: "2026-12-09"
finished: "2026-12-09"
minutes: 20
---

# OXB-7.5 Order gateway: validation filters, holds, native order operations

Plan: [OXB-7](./plan)

## Goal

Members place and cancel orders through the native API.

## Spec

SPT-3, SPT-8, XAP-2, XAP-5; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `crates/modules/spot/**` (`oxb_mod_spot`, `pnpm gen rust:module spot` + 8 `rust:operation`),
  `migrations/20261209170601_spot_markets_and_orders.sql`, `crates/app/src/modules/spot.rs`,
  `crates/app/src/adapters/spot_ledger.rs`, `crates/app/src/adapters/spot_matching.rs`,
  `packages/core/src/enums/spot.enum.ts` (`pnpm gen core:enum`)
- Modify (shared wiring, see Notes): `crates/kernel/config` (group `Engine`), `.env.example`,
  `crates/kernel/platform` (`Deps::eventlog`, `Module::background`), `crates/app/src/{drivers,run,service,single}.rs`,
  `crates/app/src/matching/mod.rs` (`ShardMap::from_config`), `crates/app/src/adapters/mod.rs`, `crates/app/src/modules/mod.rs`,
  `crates/app/Cargo.toml`, `crates/kernel/core/src/{codes,enums}.rs`, `packages/core` error codes and enums index,
  `crates/modules/users/src/domain/registry.rs`, `apps/specs/specs/oxbourse/spot.md`

## Steps

1. `pnpm gen rust:module spot`, `pnpm gen rust:operation spot …` (listSpotMarkets, placeSpotOrder, getSpotOrder,
   cancelSpotOrder, cancelAllSpotOrders, listSpotOpenOrders, listSpotOrderHistory, listSpotMyTrades),
   `pnpm gen rust:migration spot markets_and_orders`, `pnpm gen core:enum` ×5 (SpotOrderStatus, SpotOrderSide,
   SpotOrderType, SpotTimeInForce, SpotMarketStatus).
2. Config group `Engine`: `EVENTLOG_DRIVER` (memory | jetstream), `NATS_URL`, `ENGINE_SHARDS`, `SNAPSHOT_EVERY`,
   `ENGINE_MAX_INFLIGHT`; `Deps::eventlog` (memory log shared per process so `single` api + matching see one log).
3. `Service::Matching` starts one `run_shard` per shard of `ENGINE_SHARDS` (memory or object snapshots).
4. Gateway: filters (SPT-11), order row + ledger hold in one tx, place command, 1 s answer wait, 202 `pending`
   (XAP-5); cancel / cancel-all; reads (open orders, history, my trades, markets).
5. Projector per shard (`Module::background`, worker role) applies `evt.spot.<shard>` to orders, trades and the
   market's last price under a cursor lock (SPT-13).
6. Spec SPT-8..14 in `spot.md`.

## Acceptance

- [x] Members place (`placeSpotOrder`), cancel (`cancelSpotOrder`, `cancelAllSpotOrders`) and read
  (`getSpotOrder`, `listSpotOpenOrders`, `listSpotOrderHistory`, `listSpotMyTrades`, `listSpotMarkets`) through the
  native API, tag `spot`.
- [x] Filters `INVALID_TICK`, `INVALID_LOT`, `MIN_NOTIONAL`, `PRICE_BAND`; `INSUFFICIENT_FUNDS` from the hold;
  `MARKET_HALTED`, `UNKNOWN_SYMBOL`, `ENGINE_BUSY`, `ENGINE_UNAVAILABLE`, `ORDER_NOT_OPEN` (SPT-3, SPT-8, SPT-9, SPT-26).
- [x] Answers after the command is durable on the log, 202 `PENDING` after 1 s (XAP-5); `Idempotency-Key` repeats
  return the order, another payload `IDEMPOTENCY_CONFLICT` (XAP-2).
- [x] `matching` runs the shards of `ENGINE_SHARDS`; config `ENGINE_SHARDS`, `SNAPSHOT_EVERY`, `ENGINE_MAX_INFLIGHT`.

## Gates

- [x] `pnpm gates:rust`; also `check:schema-names`, `check:user-data`, `check:migrations`, `check:enums`,
  `lint:spec` (0 duplicates), `check:docs`. No tests (test ticket OXB-7.14).

## Notes

- Shared files outside a per-module file (all needed for the wiring OXB-7.3 left open): kernel config (new group),
  kernel platform (`Deps::eventlog`, `Module::background` hook: worker role spawns, shutdown aborts), `oxb_app`
  drivers / run / service / single, `.env.example`, `codes.rs` + TS error codes, `enums.rs` + core enums index,
  users data registry (`spot_orders`, `spot_trades` kept as trading records).
- ENG-581: a module may not depend on an engine, so `oxb_mod_spot` declares a `Matching` port in its own types
  (`domain/engine.rs`) and `oxb_app::adapters::SpotMatching` maps it to `oxb_engine_matching` records and codec on
  `Deps::eventlog`. `oxb_app` may not depend on a `*_port` (check:structure), so spot re-exports `NewHold`.
- For OXB-7.4 (ledger-writer): each order's hold is a real `ledger_holds` row, reference `spot:order:<orderId>`,
  key `spot:order:<orderId>:hold`, spot wallet, real book. The writer must close it when the order leaves the engine
  (`OrderRejected`, `OrderCancelled`, `OrderDone`) and settle fills from `locked`; LED-11 has no partial capture, so
  partial fills need a ledger extension (or release + re-post). The projector releases a hold only for a place
  record whose outcome is `UnknownSymbol` / `Malformed` (no engine event follows).
- For OXB-7.11 (admin markets): there is no market create / halt API nor seed yet; `spot_markets` is empty until one
  exists (rows need asset ids and scales from the asset registry). `status = halted` already refuses new orders.
- For OXB-7.8 (compat): the native enums are upper case (`BUY`, `LIMIT`, `GTC`, `POST_ONLY`, `NEW` …), close to the
  compat names; a compat `MARKET` buy by `quantity` already goes as `LIMIT IOC` at the band cap (SPT-11).
- Cluster: `EVENTLOG_DRIVER=memory` is not refused with `DEPLOY_MODE=cluster` (a config test would need changing);
  a cluster must set `jetstream`. The answer wait opens one reader per request (a JetStream consumer each); a
  per-shard waiter is a later optimisation. The projector applies one record per transaction.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 20m: oxb_mod_spot: native order operations (place/get/cancel/cancel-all/open/history/my-trades/markets), SPT-3 filters, worst-case ledger hold in the order tx, 1 s answer or 202 PENDING (XAP-5), Idempotency-Key repeats (XAP-2), per-shard projector via Module::background; Matching port + oxb_app SpotMatching adapter; config ENGINE_SHARDS/SNAPSHOT_EVERY/ENGINE_MAX_INFLIGHT/EVENTLOG_DRIVER/NATS_URL, Deps::eventlog, matching service runs run_shard per shard; SPT-8..14
