---
title: "OXB-14.43 Futures module owns the risk service: mark, funding and liquidation loops"
id: OXB-14.43
kind: phase
plan: OXB-14
status: done
area: rust
model: opus
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-14-43
blocked_by: [OXB-14.40, OXB-14.41]
specs: [ENG-580, ENG-583, RSK-1, RSK-8, RSK-28, RSK-30]
created: 2026-12-10
updated: "2026-12-10"
order: 43
started: "2026-12-10"
finished: "2026-12-10"
minutes: 5
---

# OXB-14.43 Futures module owns the risk service: mark, funding and liquidation loops

Plan: [OXB-14](./plan)

## Goal

The futures `risk` service (mark feed, funding, liquidation and trigger loops, RSK-1, RSK-8, RSK-20..34, FUT-6, FUT-7, FUT-19) lives in `oxb_mod_futures`, handed to the `risk` role by the module; `crates/app/src/{risk,mark,funding}/` are gone and the futures adapters map types only (ENG-580, ENG-583, decision of OXB-14.20).

## Spec

ENG-580 (a service lives in the module that owns its rules), ENG-583 (an adapter maps types and forwards only), ENG-584, RSK-1, RSK-8, RSK-20..34, FUT-6, FUT-7, FUT-19.

## Files owned

- Create: `apps/rust-api/crates/modules/futures/src/app/` service files for the mark feed, funding and the risk loop (ENG-582 names)
- Modify: `apps/rust-api/crates/modules/futures/{Cargo.toml,src/lib.rs}`, `apps/rust-api/crates/app/src/{risk,mark,funding}/**` (removed), `apps/rust-api/crates/app/src/adapters/futures_*.rs`, `apps/rust-api/crates/app/src/{lib,service,run}.rs`, `apps/rust-api/crates/app/src/modules/futures.rs`

## Steps

1. Move `crates/app/src/{mark,funding,risk}/mod.rs` into the futures module; the perp board it follows comes from the market-data module's service (OXB-14.41) through a port, the engine codec through the module → engine edge (OXB-14.40).
2. Review `adapters/futures_risk.rs` (298 lines), `futures_matching.rs` and `futures_risk_book.rs`: what is a rule (liquidation stages, trigger evaluation, desk positions) moves to the module; what stays maps types.
3. `oxb_app` keeps only the start of the `risk` role.

## Acceptance

- [ ] `apps/rust-api/crates/app/src/{risk,mark,funding}/` are gone; `rg -n "fn run_mark|fn run_funding" apps/rust-api/crates/app/src` finds nothing.
- [ ] Every `adapters/futures_*.rs` maps types and forwards only (ENG-583); existing futures tests pass.

## Gates

- [ ] `pnpm gates:rust`, cargo tests of the crates touched; no new tests beyond moving the existing ones (ENG-441).
- [ ] `pnpm lint:spec` 0 duplicates, `pnpm format:check`.

## Notes

From the decision of OXB-14.20 (plan Decisions): `oxb_app` is wiring only. Found merging master's futures plan into plan/oxb-14 (about 1,600 lines in `app/src/{risk,mark,funding}`).

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 5m: risk service (mark, funding, liquidation, triggers) and the engine Risk/Feeds impls moved into oxb_mod_futures; perp board via marketdata_port TickerReader; app keeps the risk role start
