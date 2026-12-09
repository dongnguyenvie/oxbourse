---
title: "OXB-4.11 Fix: Realtime: pub/sub lag drops stream frames without a gap"
id: OXB-4.11
kind: phase
plan: OXB-4
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-4-11
blocked_by: []
fixes: OXB-4.9
specs: [MKD-1, MKD-2, MKD-21, MKD-28]
created: 2026-12-09
updated: "2026-12-09"
order: 11
started: "2026-12-09"
finished: "2026-12-09"
minutes: 25
---

# OXB-4.11 Fix: Realtime: pub/sub lag drops stream frames without a gap

Plan: [OXB-4](./plan) · found by [OXB-4.9](./phase-09-test-index-replay-determinism-and-fan)

## Bug

- Failing test: apps/rust-api/crates/infra/realtime/tests/fanout_load.rs › burst_of_trades_is_never_dropped_silently
- Expected: frames received + dropped reported in gap notices = frames published (MKD-21: a dropped trade is reported by a gap frame)
- Actual: Public trades published in a burst (or under load) are lost without a gap notice: the pub/sub subscription skips a lagged broadcast buffer silently (DEFAULT_BUFFER 64 per topic), so a client gets fewer trades than were published and no gap frame: 500 trades published back to back: a client received 149 to 305 of them and 0 gap notices; at 20000 clients and 100 frames/s per stream 3 of 12 million deliveries vanish with no gap

## Files owned

- Modify: `apps/rust-api/crates/infra/pubsub/src/lib.rs`, `apps/rust-api/crates/infra/pubsub/src/redis_driver.rs`, `apps/rust-api/crates/infra/realtime/src/streams.rs`, `apps/rust-api/crates/infra/realtime/src/outbox.rs`
- Modify: `apps/rust-api/crates/infra/realtime/tests/fanout_load.rs` (only the `#[ignore]` removed)
- Spec: MKD-28 in `apps/specs/specs/oxbourse/market-data.md`

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-4.9.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [x] `pnpm gates:rust`; `pnpm lint:spec` 0 duplicates

## Notes

- Cause: `Subscription::recv` swallowed tokio broadcast `Lagged(n)` (memory driver), and the redis driver's `try_send` on a full buffer dropped silently, so the per-process stream pump never knew frames were missing.
- Fix (MKD-28): `Subscription::recv_delivery` yields `Delivery::Lagged(n)` (memory: from the broadcast; redis: a per-subscriber counter of refused messages); the stream pump adds `n` to every subscribed socket's pending `gap` for a trades stream (`Outbox::push_gap`); conflated streams ignore it. `recv` keeps its skip behaviour for other users.
- `burst_of_trades_is_never_dropped_silently` passes 5 runs of 5 in a row; the rest of `fanout_load.rs` passes.
- `fanout_load` in release, defaults: 20000 of 20000 connected in 15 s, 2,000,000 frames delivered = 200 k frames/s, 0 dropped, 0 closed 4008 or other (MKD-22 holds; every assertion of the test passed, they run before its teardown).
- For OXB-4.9 (test bug, not fixed here): `fanout_load` then never ends. Its teardown stops the readers with `Notify::notify_waiters`, which only wakes tasks parked on `notified()` at that instant; a reader mid-iteration (answering a server ping) misses it and reads forever, so `for r in readers { r.await }` waits on about 1445 of 20000 open sockets (process idle, killed after 15 min). A sticky stop signal (a `watch` channel or a cancellation token) fixes it.
- Environment, not this bug: `hub::tests::oversized_message_closes_with_1009` fails on this Windows host with a TCP reset (10054) instead of the 1009 close frame when the client writes 1 MiB; it touches no pub/sub code.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 25m: pub/sub reports lag (Delivery::Lagged), trades streams turn it into gap frames (MKD-28); burst test un-ignored and passing; fanout_load release 20k clients 200k frames/s 0 lost
