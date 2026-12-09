# 0004 Engines are event-sourced processes sharded by symbol

- Status: accepted
- Date: 2026-12-09
- Spec: EXC-92, EXC-20..24

## Context

Matching, risk and binary settlement need strict ordering per market and low latency, but different
markets are independent. A shared-state, multi-threaded design makes ordering and recovery hard to
prove; a single process caps throughput and puts every market in one failure domain.

## Decision

Engines run as separate processes, sharded by symbol: one symbol on one shard, one thread per book
(EXC-23). Each engine is event-sourced and deterministic (EXC-22): state is a pure function of the
command stream, snapshotted every `SNAPSHOT_EVERY` events (EXC-24). A `single` mode runs everything
in one process over an in-process `EventLog` for dev and the demo (EXC-98).

## Consequences

- Ordering is the stream's, so correctness is proved by a replay test per engine.
- Recovery is snapshot plus replay; restart time is bounded by the snapshot interval.
- Scaling out means adding shards; moving a symbol needs the engine stopped until rebalancing exists (v2).
- Two deploy shapes to keep working; the shared trait and one test suite run in both.
