---
title: OXB-15.43 Demo market data for every market
id: OXB-15.43
kind: phase
plan: OXB-15
status: done
area: infra
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-43
blocked_by: []
specs: [OSS-10, PAP-10, PAP-12, MKD-6]
created: 2026-12-10
updated: "2026-12-10"
order: 43
started: "2026-12-10"
finished: "2026-12-10"
minutes: 13
---

# OXB-15.43 Demo market data for every market

Plan: [OXB-15](./plan)

## Goal

On a fresh demo stack every listed market shows data: a price, chart candles and a book with both
sides, for BTC and ETH, spot and perpetual.

## Spec

OSS-10 (the demo), PAP-10 and PAP-12 (the bot quotes spot and perps; the seed funds both wallets),
XAD-22 (inventory of a perp), MKD-6 (the replay feed).

## Files owned

- Create: `apps/rust-api/crates/app/src/adapters/paper_futures.rs`,
  `apps/rust-api/crates/infra/feeds/fixtures/demo.jsonl`
- Modify: the bot's market port in `oxb_mod_paper`, the market-maker control of `oxb_mod_spot` and
  its adapter, `FuturesModule::use_cases`, the seed of `oxb_bin_cli`, `docker-compose.yml`,
  `apps/rust-api/.env.example`, `paper.md`, `trading-admin.md`, `open-source.md`

## Steps

1. The bot quotes a symbol ending in `PERP` through the futures use cases, around the index of its
   underlying, with the same limits.
2. The seed funds the bot's futures wallet; the admin status reads its perp positions.
3. A demo replay file with BTCUSDT and ETHUSDT ticks (a 3 minute loop).
4. The compose demo quotes all four markets; `.env.example` documents it.

## Acceptance

- [x] On a fresh demo stack the four books have both sides.
- [x] The index candles of BTCUSDT and ETHUSDT, which every chart of a market without trades draws, are not empty.

## Gates

- [x] `pnpm gates:rust`, `pnpm lint:spec`, `pnpm task check`, the DB suites of the changed crates

## Notes

- Proof, on a fresh compose stack: the four books had 5 bids and 5 asks, the BTCUSDT and ETHUSDT index
  candles and both perp marks were there, and the exchange logged no warning or error.
- A book is empty for a moment while its ladder is replaced (cancel, then place, PAP-13): 2 to 4%
  of 200 samples per market.
- `lastPrice` stays null until a member trades: the bot only quotes. The chart draws the index
  candles until then (OXB-15.39).
- `ledger_http::four_eyes_adjustments` failed once in the parallel run on its "newest first"
  assertion and passed when its suite ran alone.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 13m: the bot quotes the perps, the seed funds its futures wallet, the demo replays BTC and ETH; proven on a fresh compose stack
