---
title: OXB-4.10 Anonymous public-stream sockets on /v1/realtime (XAP-20) with per-IP connection caps
id: OXB-4.10
kind: phase
plan: OXB-4
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-4-10
blocked_by: [OXB-4.7]
specs: [MKD-1, MKD-2, MKD-21]
created: 2026-12-09
updated: "2026-12-09"
order: 10
started: "2026-12-09"
finished: "2026-12-09"
minutes: 5
---

# OXB-4.10 Anonymous public-stream sockets on /v1/realtime (XAP-20) with per-IP connection caps

Plan: [OXB-4](./plan)

## Goal

A client with no credentials opens `/v1/realtime`, subscribes to public streams only, and is capped per IP; the public stream frame shapes are in the spec.

## Spec

XAP-20, MKD-20, MKD-21; adds MKD-23 (frame shapes) and MKD-24 (anonymous sockets).

## Brainstorm

<!-- Only when `brainstorm: yes`: before any code, 2–3 options with trade-offs, the one chosen and
     why. Delete this section when `brainstorm: no`. -->

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create:
- Modify:

## Steps

1. <!-- generator commands first where one covers it, then hand edits -->

## Acceptance

- [x] No credentials: anonymous socket, public streams only; invalid token stays 401 (MKD-24).
- [x] Per-IP and total caps close with 4029 (`REALTIME_ANON_MAX_PER_IP`, `REALTIME_ANON_MAX_TOTAL`).
- [x] Frame data shapes for depth, trades, ticker, index, mark and candles in MKD-23; candles match the REST candle.

## Gates

- [x] <!-- fast checks only: `pnpm gates:rust`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

- Files touched: `infra/realtime/src/{hub,lib,upgrade,testutil}.rs`, `modules/realtime/src/http/realtime.rs`, `kernel/config/src/{groups,validate}.rs`, `app/src/drivers.rs`, `.env.example`, `market-data.md`, `trading-api.md` (XAP-20).
- The route keeps one operation; the 101 oneOf and `security` (`memberBearer` or none) are in the regenerated OpenAPI.
- Frame shapes other than candles are the contract for the publishers (OXB-4.5 index, depth/ticker in matching, RSK-1 mark); the web client enum copy stays with OXB-4.8.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 5m: anonymous sockets on /v1/realtime, per-IP and total caps (4029), MKD-23 frame shapes, MKD-24
