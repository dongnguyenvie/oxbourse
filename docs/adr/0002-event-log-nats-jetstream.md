# 0002 Event log is NATS JetStream

- Status: accepted
- Date: 2026-12-09
- Spec: EXC-90, EXC-21

## Context

Engines are event-sourced (ADR 0004): each shard reads a command stream and writes an event stream,
and recovers by replay. The log needs per-subject ordering, durable replay from a sequence, and
snapshot storage. It must be easy to self-host from one `docker compose up` (EXC-98). Candidates
were Kafka / Redpanda and NATS JetStream.

## Decision

We use NATS JetStream. Subjects are `cmd.<engine>.<shard>` and `evt.<engine>.<shard>`, and the
stream sequence is the engine sequence (EXC-21). Snapshots go to its object store and small state to
its KV. Code depends on the `EventLog` trait, not on NATS; `single` mode swaps in an in-process log.

## Consequences

- One small binary to run, with KV and object store built in, so the demo stack stays light.
- Per-subject ordering matches one shard per symbol (EXC-23).
- Kafka's connector and stream-processing ecosystem is given up; at this scale it is not needed.
- The trait keeps a move to another log possible without touching engine code.
