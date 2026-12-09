---
title: "OXB-12.6 Index quorum, weights and circuit breaker"
id: OXB-12.6
kind: phase
plan: OXB-12
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-12-6
blocked_by: []
specs: [MKD-2, MKD-3, MKD-4, MKD-5, MKD-8, MKD-9, MKD-14]
created: 2026-12-09
updated: "2026-12-09"
order: 6
started: "2026-12-09"
finished: "2026-12-09"
minutes: 10
---

# OXB-12.6 Index quorum, weights and circuit breaker

Plan: [OXB-12](./plan)

## Goal

The index (`oxb_infra_index`) is configured per symbol with its sources and weights, computes the
weighted median, publishes `degraded` below the quorum and freezes behind a circuit breaker when
the sources disagree, with breaker events on the log; MKD-2..5 behaviour with the defaults is
unchanged.

## Spec

MKD-8 (registry, weights, weighted median, `watched`), MKD-9 (quorum), MKD-14 (breaker), compatible
with MKD-2, MKD-3, MKD-5; consumers per MKD-14 (BIN-14, RSK-31, RSK-1, RSK-20) already treat a
missing index as a pause.

## Files owned

- Modify: `apps/rust-api/crates/infra/index/src/lib.rs` (`IndexConfig`: `quorum`, `weights`,
  `max_jump_bps`, `breaker_reset_ms`; `SourceStatus::Watched`), `aggregate.rs` (weighted median,
  quorum, breaker state machine), `service.rs` (breaker state per symbol on the grid, live and
  replay), `eventlog.rs` (breaker events on the index subject), `metrics.rs`
  (`oxb_index_breaker_total{symbol,reason}`, `oxb_index_frozen{symbol}`).
- Modify: `apps/rust-api/crates/kernel/config/src/groups.rs` (`Market`: `INDEX_WEIGHTS`,
  `INDEX_QUORUM`, `INDEX_MAX_JUMP_BPS`, `INDEX_BREAKER_RESET_MS`), `apps/rust-api/.env.example`
  (those keys with defaults, next to `INDEX_FEEDS`), `apps/rust-api/crates/app/src/index_service.rs`
  (pass them to `IndexConfig`; refuse a weight for a feed not in `INDEX_FEEDS`, a quorum above the
  feeds started, a zero total weight).
- Not here: `crates/infra/feeds` (`registry.rs`, `lib.rs`, `Cargo.toml` belong to OXB-12.1..12.5).

## Steps

0. The plan branch is based on master after plan 5 (feeds registry `oxb_infra_feeds::registry`,
   feature `all`, `INDEX_FEEDS`); merge the plan branch into the phase branch first.
1. Weighted median in `aggregate.rs`: sort used prices, walk cumulative weight to half the total,
   exactly half takes the mean with the next price; equal weights must give today's numbers, so
   the existing unit tests keep passing unchanged. MKD-3 against the weighted median of the others.
2. Quorum: `used < quorum && used >= 1` → `degraded`; `used == 0` → no tick (default quorum 2 =
   MKD-2).
3. Breaker per symbol: `Normal | Frozen { since, reason }`. Trip when `fresh >= quorum && used < quorum`
   (`disagreement`) or `|price - last_published| > max_jump_bps` (`jump`); while frozen publish no
   tick; reset after `breaker_reset_ms` of consecutive steps passing both checks, the first tick
   after reset not jump-checked. Pure function of (state, step inputs) so replay gives the same
   trips (MKD-5).
4. Events: trip and reset append `{ id: index.<SYMBOL>.<atMs>.breaker, symbol, atMs, breaker,
   reason, sources }` to `evt.index_<symbol>.0`; consumers reading index ticks must skip records
   with `breaker` (check `crates/modules/marketdata` and the mark and binary readers; if one would
   break, put the record kind behind a `kind` field and note it for OXB-12.7).
5. Config from env with defaults (`INDEX_QUORUM=2`, `INDEX_MAX_JUMP_BPS=500`,
   `INDEX_BREAKER_RESET_MS=5000`, `INDEX_WEIGHTS` empty = 1 each); `INDEX_FEEDS` stays as MKD-6
   defines it (empty = every compiled feed).

## Acceptance

- [ ] With the defaults and three equal sources every existing index test result is unchanged.
- [ ] A disagreement or jump stops publication and appends exactly one trip event; agreement for
      `INDEX_BREAKER_RESET_MS` appends one reset event and publishing resumes.
- [ ] Bad config (unknown source, quorum above sources, zero total weight) fails at start with a
      clear error.

## Gates

- [ ] `pnpm gates:rust`; no new tests (OXB-12.7). Before done: `git merge plan/oxb-12` and run
      them again.

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 10m: Weighted median, quorum, watched (weight 0), breaker (disagreement/jump; while frozen jump vs previous step; reset step publishes) per symbol live and replay; breaker records on evt.index_<symbol>.0 skipped by EventLogIndex reads (all consumers: binary, mm_bot, mark go through it); metrics oxb_index_breaker_total, oxb_index_frozen, ticks state frozen; tracing error on trip as alert; config INDEX_WEIGHTS/QUORUM/MAX_JUMP_BPS/BREAKER_RESET_MS validated at start. Existing tests unchanged; OXB-12.7: tests for trip/reset, weights, log skip (replay_records, Breaker).
