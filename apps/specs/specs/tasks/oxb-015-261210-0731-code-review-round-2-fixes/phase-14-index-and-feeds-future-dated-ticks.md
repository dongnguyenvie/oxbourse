---
title: "OXB-15.14 Index and feeds: future-dated ticks, overflow on feed input, candle range"
id: OXB-15.14
kind: phase
plan: OXB-15
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-14
blocked_by: []
specs: [MKD-2, MKD-5, MKD-27]
created: 2026-12-10
updated: "2026-12-10"
order: 14
started: "2026-12-10"
finished: "2026-12-10"
minutes: 17
---

# OXB-15.14 Index and feeds: future-dated ticks, overflow on feed input, candle range

Plan: [OXB-15](./plan)

## Goal

No single malformed or future-stamped feed tick can freeze a source price, panic the index loop or make an API answer 500.

## Spec

MKD-2, MKD-5, MKD-27; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P1** `apps/rust-api/crates/infra/index/src/aggregate.rs:73` drops any later tick older than the one held (`Some(have) if have.ts_ms > tick.ts_ms => false`) and `:110` never marks a future-dated price stale (`at_ms.saturating_sub(l.ts_ms) > stale_ms`); the only bound is `ts_in_range` (year 9999, `service.rs:28,150`). One tick stamped hours ahead (clock bug, s/µs slip) pins that source's price as fresh and drops every real tick; with 2 sources (no outlier check) it moves the index that binary rounds lock and settle on and that the mark uses.
- **P2** `aggregate.rs:192` (`price + next`) and `:205` (`(price - reference).abs() * Decimal::from(10_000u32)`) use panicking `Decimal` operators: a price ≈ 8e24 (accepted by `Decimal::from_str`) panics the index loop for every symbol. Two drivers in `apps/rust-api/crates/infra/feeds/src/` use unchecked integer maths on feed input: a parsed year of any `i64` (`grep -n year` in the drivers, lines 114-115 of one) and a seconds-to-ms `s * 1000` (line 103 of another); find every `* 1000` / date arithmetic on parsed fields there.
- **P3** `apps/rust-api/crates/modules/marketdata/src/infra/store.rs:118`: a huge `from`/`to` passes validation and Postgres `to_timestamp` fails out of range: 500 instead of 422.
- **P3** `apps/specs/specs/oxbourse/market-data.md` *Feed adapters* table still marks four sources `planned` although their drivers exist in `crates/infra/feeds/src/`.

## Expected

Drop (and log) ticks more than a small skew (e.g. 5 s, a setting) ahead of the service clock, written into MKD-5; `checked_*` on every feed and aggregate operation, rejecting the tick; candle bounds validated to the representable range; the feed table current.

## Files owned

- Modify: `apps/rust-api/crates/infra/index/src/{aggregate,service}.rs`, `apps/rust-api/crates/infra/feeds/src/*.rs` (drivers with unchecked maths), `apps/rust-api/crates/modules/marketdata/src/infra/store.rs`, `apps/rust-api/crates/modules/marketdata/src/http/` (candle query bounds), `apps/specs/specs/oxbourse/market-data.md`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [x] Finding 1 no longer holds (re-check its file:line).
- [x] Finding 2 no longer holds (re-check its file:line).
- [x] Finding 3 no longer holds (re-check its file:line).
- [x] Finding 4 no longer holds (re-check its file:line).

## Gates

- [x] `pnpm gates:rust`
- [x] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 17m: Live index drops ticks more than INDEX_MAX_SKEW_MS (5000) ahead; feed and aggregate arithmetic cannot panic; candle bounds are 422; feed table current. DB suites 30/30.
