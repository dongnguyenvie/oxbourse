---
title: "OXB-15.50 Thin markets: chart history and recent trades"
id: OXB-15.50
kind: phase
plan: OXB-15
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: fix/oxb-15-50
blocked_by: [OXB-15.49]
specs: [XUI-2, XUI-32, MKD-31, FCT-6, FCT-10, FCT-25]
created: 2026-12-10
updated: "2026-12-10"
order: 50
started: "2026-12-10"
finished: "2026-12-10"
minutes: 42
---

# OXB-15.50 Thin markets: chart history and recent trades

Plan: [OXB-15](./plan)

## Goal

A market with few trades still charts its price history and lists its recent trades, on spot and
futures; the demo faucet says which cap was passed and what is left today.

## Spec

XUI-2 (changed: index candles fill the times without trades), XUI-32 and MKD-31 (new: recent-trades
snapshot), FCT-6 (new: allowance), FCT-10 and FCT-25 (changed).

## Files owned

- Create: `listRecentTrades` (marketdata), `getFaucetAllowance` (faucet), `apps/rust-api/crates/app/tests/recent_trades_http.rs`
- Modify: `apps/web/app/features/{chart,spot-market,faucet}`, the futures trade view, EN / VI locales

## Steps

1. Chart: draw the market candle where the market traded, the index candle elsewhere, history and live.
2. Recent trades: snapshot from the feeds' views, merged with the stream by trade id; panel added to futures.
3. Faucet: `limitType` on the refusal, Left today row, Max button, daily check before sending.

## Acceptance

- [x] One trade on a fresh database leaves the index history on the chart (checked in headless Chrome).
- [x] That trade is listed under Recent trades after a page load (`recent_trades_http.rs`, browser).
- [x] The faucet dialog shows Left today and Max fills the most allowed (`wallet-screen.test.mjs`, `faucet_ops_http.rs`, browser).

## Gates

- [x] `pnpm gates:web`, `pnpm check:api:web`, `pnpm lint:spec`, `pnpm gates:rust`, web tests, the faucet and marketdata crate tests and their API suites

## Notes

The faucet part was added by the coordinator mid-run; the separate per-top-up and daily messages
came from master (8e939456) and are reused.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 42m: Thin-market chart and recent trades fixed; faucet Left today, Max and limitType
