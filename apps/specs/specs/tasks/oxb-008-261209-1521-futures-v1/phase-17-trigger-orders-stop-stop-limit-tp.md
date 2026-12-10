---
title: "OXB-8.17 Trigger orders (stop, stop-limit, TP/SL) and futures depth"
id: OXB-8.17
kind: phase
plan: OXB-8
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-8-14
blocked_by: [OXB-8.9]
specs: [FUT-3, FUT-7, FUT-8, FUT-9, FUT-12, FUT-17, RSK-24, RSK-28]
created: 2026-12-09
updated: "2026-12-09"
order: 17
started: "2026-12-09"
finished: "2026-12-09"
minutes: 30
---

# OXB-8.17 Trigger orders (stop, stop-limit, TP/SL) and futures depth

Plan: [OXB-8](./plan)

## Goal

Stop, stop-limit and TP/SL orders are taken by `placeFuturesOrder` and the compat API, held
`untriggered` until a mark or last tick fires them through `TriggerBook` in the risk service, and
the futures page shows a live order book from a public futures depth operation and stream.

## Spec

FUT-3, FUT-7..10, FUT-12, FUT-17, RSK-24, RSK-28; new rules take the next free FUT / XAP / XUI /
MKD ids on the branch (ENG-531).

## Files owned

- Create: `apps/rust-api/migrations/20261209181900_futures_trigger_orders.sql`,
  `apps/rust-api/crates/modules/futures/src/app/triggers.rs`,
  `apps/rust-api/crates/modules/futures/src/{app,http}/get_futures_depth.rs`,
  `apps/web/app/features/futures-trade/futures-trade-api.ts`
- Modify: `apps/rust-api/crates/modules/futures/**` (order types, gateway, cancel, projector,
  streams, compat), `apps/rust-api/crates/app/src/risk/mod.rs`, `apps/rust-api/crates/app/src/adapters/{futures_matching,spot_depth,mod}.rs`,
  `apps/rust-api/crates/app/src/modules/futures.rs`, `packages/core` (futures enums),
  `apps/web/app/features/futures-trade/**`, the futures page, `apps/web/i18n/locales/{en,vi}.json`,
  `apps/specs/specs/oxbourse/{futures,trading-api,trading-web,market-data}.md`

## Steps

1. Base `origin/plan/oxb-8`, merge `origin/task/oxb-8-9` (merge, never rebase).
2. Migration (timestamp after every migration on the branch): `futures_orders` stop columns
   (`stop_price`, `working_type`, `close_position`, `parent_order_id`, `trigger_msg_id`,
   `triggered_at`), types `stop_market` / `stop_limit` / `take_profit` / `stop_loss`, status
   `untriggered`.
3. `placeFuturesOrder` contract: types, `stopPrice`, `workingType`, `closePosition`, attached
   `takeProfitPrice` / `stopLossPrice`; admission (FUT-9, `WOULD_IMMEDIATELY_TRIGGER`), the
   `untriggered` row and its hold; cancel and cancel-all of untriggered orders.
4. Risk loop: trigger book from the stored untriggered orders on every mark tick and every last
   price of `evt.perp.<shard>`; fired orders turn `pending` in one transaction (OCO siblings and
   reduce-only leftovers expire) and are appended under `trigger:<symbol>:<mark|last>:<seq>:<id>`;
   a lost append is sent again; liquidation expires the member's conditional orders.
5. Projector: an order that ends unfilled expires its attached TP/SL; a position that goes flat
   expires its armed TP/SL (FUT-8).
6. Compat `/fapi/v1/order` types `STOP`, `STOP_MARKET`, `TAKE_PROFIT_MARKET` with `stopPrice`,
   `workingType`, `closePosition`; order shapes and `ORDER_TRADE_UPDATE` carry them; private
   `orders` frames too.
7. `getFuturesDepth` and `depth.<symbol>` for perp symbols, on the spot market-data feed of the perp
   shards.
8. Web: stop / stop-limit types and TP/SL fields in `features/futures-trade`, order book panel on
   the futures page (EN, VI).
9. Spec, then `pnpm task done OXB-8.13 --note "triggers moved to OXB-8.17"`.

## Acceptance

- [x] Conditional orders are admitted by FUT-9, held `untriggered` with their margin, fired by
      `TriggerBook` on mark or last ticks under the FUT-7 message id, OCO and reduce-only rules
      applied (FUT-7, FUT-8, FUT-10); integer money only, every hold released once.
- [x] Attached TP/SL arm on the parent's first fill and expire when it ends unfilled; armed TP/SL
      expire when the position goes flat (FUT-8).
- [x] Futures depth snapshot and stream; the futures page shows the book and takes stop and TP/SL
      orders.

## Gates

- [x] `pnpm gates:rust`, `pnpm gates:web`, `pnpm lint:spec` 0 duplicates, `check:migrations`,
      `check:user-data`, `typecheck:all`; no tests (OXB-8.12).

## Notes

- Renumbered from OXB-8.14 (the test phase filed 8.14..8.16 on `task/oxb-8-12`); branch
  `task/oxb-8-14`. Migration `20261209181900_futures_trigger_orders.sql`.
- Design: the stored `untriggered` rows are the trigger book's source of truth. The risk loop
  rebuilds `TriggerBook` per tick from them (armed = no parent or the parent filled), so a restart
  loses nothing and needs no trigger snapshot; the module applies a tick's decisions in one
  transaction (status check `untriggered`), then appends under the FUT-7 message id; a lost append
  is re-sent under the same id (FUT-19). Arming, parent-ended and position-flat expiries happen in
  the projector's transaction (FUT-8, FUT-18).
- A fired market execution goes as an IOC limit at the slippage cap around the firing tick's
  price; its hold stays the one placed at the cap around the stop price (settlement takes at most
  the hold, FUT-13).
- Depth: `SpotDepth` generalized over the engine name in `adapters/spot_marketdata_depth.rs`
  (`FuturesDepth` on `perp`); the web reuses the spot `OrderBookPanel` with `fetchPerpDepth`.
- New rules: FUT-18, FUT-19, FUT-20, XAP-39, XUI-16, MKD-29; edited FUT-12, FUT-17, RSK-28,
  XAP-36, XUI-15. New code `WOULD_IMMEDIATELY_TRIGGER` (compat `-2021`).
- Tests for OXB-8.12 to un-ignore: the 4 stop / TP-SL stubs of `oxb_engine_risk` `tests/tables.rs`,
  `getFuturesDepth` (app and http), `placeFuturesOrder` rules and http (conditional types).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 30m
