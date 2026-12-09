---
title: "OXB-4.9 Test: index replay determinism and fan-out load test"
id: OXB-4.9
kind: phase
plan: OXB-4
status: done
area: test
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-4-9
blocked_by: [OXB-4.2, OXB-4.3, OXB-4.4, OXB-4.5, OXB-4.6, OXB-4.7, OXB-4.8, OXB-4.11, OXB-4.12]
specs: [MKD-22, EXC-22]
created: 2026-12-09
updated: "2026-12-09"
order: 9
started: "2026-12-09"
rerun: yes
minutes: 25
finished: "2026-12-09"
---

# OXB-4.9 Test: index replay determinism and fan-out load test

Plan: [OXB-4](./plan)

## Goal

Replay gives identical index ticks; the load test meets MKD-22 or records the gap.

## Spec

MKD-22, EXC-22; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create:
- Modify:

## Steps

1. <!-- generator commands first where one covers it, then hand edits -->

## Acceptance

- [ ] <!-- checkable result -->

## Gates

- [ ] <!-- fast checks only: the gate command of the area (pnpm gates:<area>); pnpm format:check (markdown is formatted by hand); no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

Covered: index aggregator (median of 3 / mean of 2 / degraded on 1 / absent on 0, outliers, staleness, apply rules), index replay determinism (fixture exact values, a seeded 6000-tick multi-symbol stream replayed 3 times byte-identical, incremental `push` = batch `replay`, `ReplayFeed` rewind, replayed into the event log twice stores once), the `IndexLog` contract suite on the memory event log, the feed driver contract suite (replay, and binance / bybit / okx against a local WebSocket server playing recorded messages: subscribe frame, ticks in order, close and drop become `FeedError::Connection`, `run` reconnects), backoff, heartbeat, the candle domain helpers, and the realtime fan-out tests (200 clients in order, conflation, stalled client 4008 while 20 readers are unaffected).

MKD-22 load test (`fanout_load`, release, geekom: Ryzen 9 8945HS 16 threads, 31 GB, Windows 11, clients and server in one process over loopback, 8 KiB socket buffers, explicit source ports and 127.0.0.2.. source addresses to get past the 16 k dynamic port range): 20000 clients connected in 7 to 10 s; at 10 frames/s each, 2000000 frames delivered in the 10 s window = 200 k frames/s, 0 closed with 4008, 0 gap; at 30 frames/s 3.6 M delivered = 600 k frames/s with nothing lost. MKD-22 is met on this hardware. At 100 frames/s (1.5 M frames/s) 3 of 12 million deliveries vanish with no gap notice: bug OXB-4.11 (pub/sub lag), whose test `burst_of_trades_is_never_dropped_silently` is ignored until the fix.

Not run: the Postgres-backed marketdata stubs (`candles_rules`, the HTTP `candles` contract, the router test, `PgStore` candle folding) need a database; no Postgres is installed on this machine and the running container belongs to another worker, so they stay `#[ignore]` stubs. JetStream driver cases need `NATS_URL`; not run.

Observation, not filed (the spec allows it, MKD-3): with exactly three fresh sources each is measured against the mean of the other two, so one source more than about 2 % off makes all three outliers and the index is not published.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → blocked (Dong Nguyen): waiting for OXB-4.11
- 2026-12-09 waiting for OXB-4.12 too
- 2026-12-09 blocked → done (Dong Nguyen): suites pass; fanout_load teardown uses a sticky watch channel; MKD-28 renumber of the 4.11 gap rule; the 20k-socket release run needs loopback aliases (macOS got 10004 of 20000 sockets)
