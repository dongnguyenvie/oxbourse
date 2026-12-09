---
title: "OXB-14.8 Realtime wire shapes: trades side, depth and ticker frames, private sequence"
id: OXB-14.8
kind: phase
plan: OXB-14
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-14.7, OXB-14.6]
specs: [MKD-13, MKD-25, XAP-21, XUI-8]
created: 2026-12-09
updated: "2026-12-09"
order: 8
---

# OXB-14.8 Realtime wire shapes: trades side, depth and ticker frames, private sequence

Plan: [OXB-14](./plan)

## Goal

Server and web agree on one documented frame shape per stream; recent trades show the right side and recover after a reconnect.

## Spec

MKD-13, MKD-25, XAP-21, XUI-8; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P1** `apps/rust-api/crates/app/src/marketdata/view.rs:73-78` sends `takerSide: "BUY"|"SELL"`; the web types it `'buy' | 'sell'` (`apps/web/app/features/spot-market/spot-market-types.ts:24`) and tests `=== 'buy'` (`apps/web/app/features/spot-market/components/recent-trades-panel.vue:31`): every trade renders as a sell. MKD-25 asks for `side` lower-case.
- **P2** MKD-13 (`apps/specs/specs/oxbourse/market-data.md:32`) and MKD-25 (`:40`) give different depth/trade/ticker shapes (`{U,u,b,a}` vs `{symbol,lastUpdateId,U,u,bids,asks}`, snapshot frame, 24 h ticker fields); the code follows MKD-13.
- **P2** Private frames carry no per-member sequence: `apps/rust-api/crates/app/src/adapters/spot_notify.rs:35-39` sends `{type, data:{symbols}}` (XAP-21, XUI-8).
- **P2** `apps/web/app/features/spot-market/composables/use-recent-trades.ts:19` calls `useRealtimeStream` without `onReconnect`; the list starts empty and does not recover (XUI-8). There is no public recent-trades read to seed it.

## Expected

One shape in the spec (fix MKD-25 or the code), core enum for the side, a sequence on private frames (or XAP-21 marked deferred), and a recent-trades seed + resync on reconnect.

## Files owned

- Modify: `apps/rust-api/crates/app/src/marketdata/view.rs`, `apps/rust-api/crates/app/src/adapters/spot_notify.rs`, `apps/specs/specs/oxbourse/market-data.md`, `apps/specs/specs/oxbourse/trading-api.md` (XAP-21 only), `apps/web/app/features/spot-market/spot-market-types.ts`, `apps/web/app/features/spot-market/components/recent-trades-panel.vue`, `apps/web/app/features/spot-market/composables/use-recent-trades.ts`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).
- [ ] Finding 4 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`
## Notes

## Log
