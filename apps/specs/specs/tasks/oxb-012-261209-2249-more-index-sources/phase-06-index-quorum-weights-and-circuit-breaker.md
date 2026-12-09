---
title: "OXB-12.6 Index quorum, weights and circuit breaker"
id: OXB-12.6
kind: phase
plan: OXB-12
status: todo
area: rust
model: opus
brainstorm: no
priority: P1
owner:
branch:
blocked_by: []
specs: [MKD-2, MKD-3, MKD-4, MKD-5, MKD-7, MKD-8, MKD-9]
created: 2026-12-09
updated: 2026-12-09
order: 6
---

# OXB-12.6 Index quorum, weights and circuit breaker

Plan: [OXB-12](./plan)

## Goal

The index (`oxb_infra_index`) is configured per symbol with its sources and weights, computes the
weighted median, publishes `degraded` below the quorum and freezes behind a circuit breaker when
the sources disagree, with breaker events on the log; MKD-2..5 behaviour with the defaults is
unchanged.

## Spec

MKD-7 (registry, weights, weighted median, `watched`), MKD-8 (quorum), MKD-9 (breaker), compatible
with MKD-2, MKD-3, MKD-5; consumers per MKD-9 (BIN-14, RSK-31, RSK-1, RSK-20) already treat a
missing index as a pause.

## Files owned

- Modify: `apps/rust-api/crates/infra/index/src/lib.rs` (`IndexConfig`: `quorum`, `weights`,
  `max_jump_bps`, `breaker_reset_ms`; `SourceStatus::Watched`), `aggregate.rs` (weighted median,
  quorum, breaker state machine), `service.rs` (breaker state per symbol on the grid, live and
  replay), `eventlog.rs` (breaker events on the index subject), `metrics.rs`
  (`oxb_index_breaker_total{symbol,reason}`, `oxb_index_frozen{symbol}`).
- Create: `apps/rust-api/crates/infra/index/src/sources.rs` (parse `INDEX_SOURCES` and
  `INDEX_WEIGHTS`, refuse an unknown driver, a quorum above the configured sources and a symbol a
  source cannot quote, MKD-6..8).
- Modify: the env example of rust-api (new `INDEX_*` keys with defaults) if one exists; the
  feeds `lib.rs` and `Cargo.toml` are owned by OXB-12.1..12.5, not here.

## Steps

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
   `INDEX_BREAKER_RESET_MS=5000`, `INDEX_SOURCES` default all compiled drivers, `INDEX_WEIGHTS`
   default 1 each).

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
