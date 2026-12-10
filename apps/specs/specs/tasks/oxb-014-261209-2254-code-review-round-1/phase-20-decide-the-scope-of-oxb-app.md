---
title: "OXB-14.20 Decide the scope of oxb_app: services, money rules and adapters"
id: OXB-14.20
kind: phase
plan: OXB-14
status: done
area: spec
model: opus
brainstorm: yes
priority: P2
owner: Dong Nguyen
branch: task/oxb-14-20
blocked_by: [OXB-14.1, OXB-14.7, OXB-14.14, OXB-14.18]
specs: [ENG-580, ENG-583]
created: 2026-12-09
updated: "2026-12-10"
order: 20
started: "2026-12-10"
finished: "2026-12-10"
minutes: 126
---

# OXB-14.20 Decide the scope of oxb_app: services, money rules and adapters

Plan: [OXB-14](./plan)

## Goal

ENG-580/583 and the code agree on where the exchange services and the trade posting rules live.

## Spec

ENG-580, ENG-583; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Brainstorm

1. **Amend ENG-580/583 to a `services` group**: a new crate group (or `app/` folders) for engine IO hosts, and adapters allowed to start feeds. Least code moved; but money rules (`trade_entry`) stay outside the module layer checks (ENG-582) and the gate cannot tell wiring from logic.
2. **Keep `oxb_app` wiring only and move the logic to the owning modules** (chosen): the owner decision of this plan is "oxb_app wiring-only: port adapters only, logic in the owning module". Spot owns its posting rule and shard runner, marketdata its feeds, views, candles and index service, paper the market-maker bot; modules may use the pure engine crates. More code moves, done in follow-up phases so this spec phase owns no Rust file another wave holds.
3. **Move only `trade_entry`**, leave the services in `app`: closes the money-rule finding but leaves ENG-580 contradicted by the shard runner, feeds and bot.

Chosen 2: ENG-580 says `app` holds no business or money rule and no service loop, a service lives in the module that owns its rules and is handed to the process by it, there is no `services` group; ENG-583 says what an adapter may do (type mapping and forwarding: no task, no loop, no event log or table read, no state) and names the real adapter path `app/src/adapters/<consumer>_<provider>.rs`; ENG-584 says `oxb_app` starts the services modules hand it. Follow-ups: OXB-14.40 (spot: `trade_entry`, decoder, shard runner; ENG-581 module → engine edge with `check:structure`), OXB-14.41 (marketdata: feeds, views, candles, index service; `spot_depth` adapter maps types only), OXB-14.42 (paper: market-maker bot).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P2** `oxb_app` (wiring only, ENG-580) holds the shard runner (`apps/rust-api/crates/app/src/matching/shard.rs`, 477 lines), `marketdata/` (depth, ticker), `mm_bot/` and `apps/rust-api/crates/app/src/matching/ledger.rs:83` `pub fn trade_entry` (fee and posting rules); `apps/rust-api/crates/app/src/adapters/spot_marketdata_depth.rs:80-85` starts feeds although ENG-583 limits an adapter to type mapping. Money rules in `app` bypass the module layer checks.

## Expected

Either amend ENG-580/583 (a `services` group, what an adapter may do) or open follow-up phases that move `trade_entry` into ledger/spot and the services into modules/engines. Record the decision with `pnpm task decide OXB-14`.

## Files owned

- Modify: `apps/specs/specs/oxbourse/engineering.md` (ENG-580, ENG-583), this plan (follow-up phases)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [x] Finding 1 no longer holds as a spec question: ENG-580/583/584 state the scope, and the code it names moves in OXB-14.40 (`matching/ledger.rs:83` `trade_entry`, `matching/shard.rs`), OXB-14.41 (`marketdata/`, `adapters/spot_marketdata_depth.rs:80-85`) and OXB-14.42 (`mm_bot/`).

## Gates

- [x] `pnpm gates:spec` (`pnpm lint:spec` 0 duplicates)
- [x] `pnpm format:check`
## Notes

- Coordinator additions (2026-12-10): the ledger's `asset_by_code` read of `assets` (a `TABLE_EXCEPTIONS` line from OXB-14.19) and OXB-14.37 (wallet and faucet reading `assets` / `asset_networks`) are done here. The ledger never used the asset in its own rules, so it declares no trait: the binary and paper consumers already ask for their asset in their own traits, and their adapters read it through `LedgerAssets` (assets reader). Wallet declares `AssetRegistry` and faucet `Assets` in their `app/`; `oxb_app` adapts the assets reader (`WalletAssets`, `FaucetAssets`); the assets port publishes the wallet's thresholds (withdrawal limits, `sweep_min`, `hot_wallet_max`); wallet's views of the registry are pure functions (`domain/registry.rs`) with the old queries' filters and order; the sweep query joins the registry networks as `unnest` arrays; withdrawals store their asset code and scale (migration `20261210190300_wallet_withdrawals_asset_snapshot`). WAL-2 states the ownership; `TABLE_EXCEPTIONS` is empty.
- Follow-up phases renumbered OXB-14.40..42 after the plan merges (34..39 were taken); OXB-14.43 covers the futures `risk` service master added to `oxb_app`.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 2h 6m: ENG-580/583/584: oxb_app wiring only; follow-ups OXB-14.40..40; ledger, wallet and faucet read the asset registry through consumer traits (TABLE_EXCEPTIONS empty)
