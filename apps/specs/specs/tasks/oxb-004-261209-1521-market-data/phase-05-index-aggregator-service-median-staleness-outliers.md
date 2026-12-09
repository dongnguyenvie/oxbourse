---
title: "OXB-4.5 Index aggregator service: median, staleness, outliers, degraded flag, index events"
id: OXB-4.5
kind: phase
plan: OXB-4
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-4-5
blocked_by: [OXB-4.1]
specs: [MKD-2, MKD-3, MKD-4, MKD-5]
created: 2026-12-09
updated: "2026-12-09"
order: 5
started: "2026-12-09"
finished: "2026-12-09"
minutes: 6
---

# OXB-4.5 Index aggregator service: median, staleness, outliers, degraded flag, index events

Plan: [OXB-4](./plan)

## Goal

Index ticks published on the log every 250 ms and deterministic on replay.

## Spec

MKD-2, MKD-3, MKD-4; MKD-5 (index mechanics: 250 ms grid, tick shape and id, event log subject,
replay) and the MKD-3 details (3-source minimum, metric name) written in this commit (ENG-531).

## Files owned

- Create: `apps/rust-api/crates/infra/index/` (`oxb_infra_index`, from `pnpm gen rust:component
  index memory`, the memory driver replaced by `eventlog`)
- Modify: `apps/rust-api/Cargo.lock`, `apps/specs/specs/oxbourse/market-data.md`

## Steps

1. `pnpm gen rust:component index memory`, then the crate by hand: `Aggregator` (pure median,
   staleness, outliers, degraded), `service::run` (live, 250 ms wall-clock grid) and `Replayer` /
   `replay` / `replay_feed` (grid on tick timestamps), `IndexLog` with the `eventlog` driver
   (`EventLogIndex`: append, `first_at_or_after` by binary search, `latest`), `IndexMetrics`.
2. Spec MKD-3 details and MKD-5.

## Acceptance

- [x] The index is the median of fresh sources, outliers excluded with 3+ sources, `degraded` on
      one, absent on none (MKD-2, MKD-3).
- [x] Ticks go to the event log as `evt.index_<symbol>.0` with source prices and a deterministic
      id; a replay of the same ticks yields the same index ticks (MKD-4, MKD-5).
- [x] `IndexLog::first_at_or_after` gives what the binary scheduler's `IndexTicks` needs (BIN-3).

## Gates

- [x] `pnpm gates:rust`; plan branch merged and gates run again.

## Notes

- Not wired yet (shared files, a wiring ticket): `crates/app` `service::engine` for
  `Service::Marketdata` should build an `EventLog` (memory in single mode, JetStream in cluster),
  spawn `oxb_infra_feeds::run` per enabled feed into one `mpsc` channel, and run
  `oxb_infra_index::service::run(rx, cfg, Outputs { log: Arc::new(EventLogIndex::new(log)),
  metrics: IndexMetrics::new(metrics.registry()).ok().map(|m| m.with_feed_staleness(metrics.feed_staleness.clone())),
  fanout }, stop)`. `INDEX_STALE_MS` / `INDEX_OUTLIER_BPS` are `IndexConfig` fields with the spec
  defaults; reading them from env belongs in `oxb_kernel_config`.
- Binary scheduler (OXB-5.2): replace `NoIndexTicks` in `crates/app/src/adapters/binary_marketdata.rs`
  with an adapter over `Arc<dyn oxb_infra_index::IndexLog>`: `first_at_or_after(index_symbol, at)`
  calls `log.first_at_or_after(&normalize_symbol(index_symbol), at.timestamp_millis())` and maps
  `IndexTick { id, at_ms, price, .. }` to `oxb_mod_binary::IndexTick { id, at:
  DateTime::from_timestamp_millis(at_ms), price }`. The binary process needs the same event log
  as marketdata (JetStream in cluster mode).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 6m: oxb_infra_index: pure median aggregator with staleness, outlier exclusion and degraded flag, live 250 ms grid service, deterministic replay, eventlog-backed IndexLog with first_at_or_after for the binary scheduler, metrics; spec MKD-3 details and MKD-5
