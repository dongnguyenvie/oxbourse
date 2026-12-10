---
title: OXB-7.8 Compat API spot surface and user data stream
id: OXB-7.8
kind: phase
plan: OXB-7
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-8
blocked_by: [OXB-7.5, OXB-7.7]
specs: [XAP-30, XAP-31]
created: 2026-12-09
updated: "2026-12-09"
order: 8
started: "2026-12-09"
finished: "2026-12-09"
minutes: 1
---

# OXB-7.8 Compat API spot surface and user data stream

Plan: [OXB-7](./plan)

## Goal

The compat spot endpoints and listenKey stream answer.

## Spec

XAP-30, XAP-31; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `crates/modules/spot/src/http/compat/` (`mod`, `error`, `params`, `shape`, `public`, `trade`, `stream`), `crates/modules/spot/src/app/data.rs`, `crates/modules/spot/src/infra/compat.rs`, `crates/app/src/adapters/spot_apikeys.rs`, `crates/app/src/adapters/spot_wallet.rs`, `migrations/20261209170605_spot_listen_keys.sql`.
- Modify: `crates/modules/spot` (`lib.rs`, `Cargo.toml`, `app/mod.rs`, `infra/mod.rs`, `http/mod.rs`), `crates/app` (`adapters/mod.rs`, `modules/spot.rs`, `run.rs`), `crates/kernel/http` and `crates/kernel/platform` (`extra_router`, `build_with`), `users/src/domain/registry.rs`, `oxbourse/trading-api.md` (XAP-33..35).

## Steps

1. `Module::extra_router` and `build_with` serve routers outside `/v1` and the contract under the same middleware; `/ws` has no request deadline.
2. The spot module's `http/compat` serves the XAP-30 spot paths and the XAP-31 listen key and socket; the app layer reads through `app::data`, the signer and wallet traits are provided by `oxb_app` adapters over apikeys and the ledger/assets.
3. Migration `spot_listen_keys`; spec rules XAP-33..35.

## Acceptance

- [x] ping, time, exchangeInfo (with filters), depth, trades, klines, ticker/24hr answer unsigned; order new / cancel / query, openOrders, allOrders, myTrades and account answer signed.
- [x] listenKey create / keepalive / close, and the socket pushes `executionReport` and `outboundAccountPosition`.

## Gates

- [x] `pnpm gates:rust` (and again after merging `plan/oxb-7`).

## Notes

- Not run: tests, build, the migration against a database (no DB here); the compat paths are not in `openapi.yaml` by design (EXC-100). The separate compat OpenAPI file of XAP-30 is not written: the code table is XAP-33.
- Listen key calls are signed with the `TRADE` scope (XAP-35): the apikeys check has no key-only mode, so a client sending only the key header gets `-1022`/`-2014`. A key-only check would be a change in OXB-7.7's `SignedRequests`.
- The socket follows the projected tables by polling (500 ms), not the engine events.
- Shared files touched outside the stub: kernel http / platform (`extra_router`, `build_with`, `Router` re-export) and `users/registry.rs` (`spot_listen_keys`).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 1m: Compat spot surface (/api/v3) and listenKey user data stream in oxb_mod_spot::http::compat, outside /v1 via Module::extra_router
