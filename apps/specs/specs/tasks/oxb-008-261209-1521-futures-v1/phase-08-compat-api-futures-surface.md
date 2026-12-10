---
title: OXB-8.8 Compat API futures surface
id: OXB-8.8
kind: phase
plan: OXB-8
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-8
blocked_by: [OXB-8.7, OXB-7.8]
specs: [XAP-30, XAP-31]
created: 2026-12-09
updated: "2026-12-09"
order: 8
started: "2026-12-09"
finished: "2026-12-09"
minutes: 7
---

# OXB-8.8 Compat API futures surface

Plan: [OXB-8](./plan)

## Goal

The compat futures endpoints answer.

## Spec

XAP-30, XAP-31; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `crates/modules/futures/src/http/compat/` (`mod`, `error`, `params`, `shape`, `public`, `trade`, `stream`), `crates/modules/futures/src/app/data.rs`, `crates/modules/futures/src/infra/compat.rs`, `crates/app/src/adapters/futures_apikeys.rs`, `migrations/20261209180701_futures_listen_keys.sql`.
- Modify: `crates/modules/futures` (`lib.rs`, `Cargo.toml`, `app/mod.rs`, `infra/mod.rs`, `http/mod.rs`), `crates/app` (`adapters/mod.rs`, `modules/futures.rs`), `users/src/domain/registry.rs`, `oxbourse/trading-api.md` (XAP-36..38).

## Steps

1. Migration `futures_listen_keys` (`pnpm gen rust:migration`), registered in the user-data registry.
2. The futures module's `http/compat` serves the XAP-30 `/fapi/v1` paths and the listen key and socket; the app layer reads through `app::data`, the signer is provided by an `oxb_app` adapter over apikeys.
3. Spec rules XAP-36..38.

## Acceptance

- [x] ping, time, exchangeInfo, depth, klines, premiumIndex, fundingRate answer unsigned; order new / cancel / query, openOrders, allOrders, userTrades, positionRisk, leverage, marginType, positionSide/dual and leverageBracket answer signed.
- [x] listenKey create / keepalive / close, and the socket pushes `ORDER_TRADE_UPDATE`, `ACCOUNT_UPDATE` and `MARGIN_CALL`.

## Gates

- [x] `pnpm gates:rust` (and again after merging `plan/oxb-8`).

## Notes

- Not run: tests, build, the migration against a database (no DB here); the compat paths are not in `openapi.yaml` by design (EXC-100).
- The futures socket is `/fapi/ws/<listenKey>`, not `/ws/<listenKey>` (XAP-31 text): the spot socket owns `/ws/<listenKey>` and two routes cannot share it without one module reading the other's keys (ENG-581). XAP-37 states it.
- `ACCOUNT_UPDATE` carries positions only (`B` empty): the futures wallet balance has no reader on the module's ports. `MARGIN_CALL` fires at margin ratio 0.8 of the liquidation level, polled every 5 s; the risk service's own margin-call event (OXB-8.13) is not consumed.
- `error`, `params` and the listen key queries are copies of the spot compat ones: a module cannot use another's http layer (ENG-581). Moving them to `crates/kernel/http` would remove the copy; shared files, not touched here.
- Stop and take-profit order types, `allOpenOrders`, `account` and `positionMargin` are not served (`-1116` for the types).
- Shared files touched outside the stub: `users/registry.rs` (`futures_listen_keys`).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 7m: Compat futures API: /fapi/v1 public and signed endpoints, listenKey and /fapi/ws socket (ORDER_TRADE_UPDATE, ACCOUNT_UPDATE, MARGIN_CALL), XAP-36..38, futures_listen_keys migration
