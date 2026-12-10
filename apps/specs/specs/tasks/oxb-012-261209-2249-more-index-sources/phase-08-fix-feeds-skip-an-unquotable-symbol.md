---
title: "OXB-12.8 Fix: Feeds skip an unquotable symbol instead of stopping (MKD-7)"
id: OXB-12.8
kind: phase
plan: OXB-12
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-12-8
blocked_by: []
fixes: OXB-12.7
specs: [MKD-1, MKD-2, MKD-3, MKD-5, MKD-7, MKD-8, MKD-9, MKD-14]
created: 2026-12-09
updated: "2026-12-10"
order: 8
started: "2026-12-10"
finished: "2026-12-10"
minutes: 2
---

# OXB-12.8 Fix: Feeds skip an unquotable symbol instead of stopping (MKD-7)

Plan: [OXB-12](./plan) · found by [OXB-12.7](./phase-07-test-feed-contract-suites-for-new)

## Bug

- Failing test: cargo test -p oxb_infra_feeds --all-features unquotable_symbol_is_skipped_not_fatal -- --include-ignored
- Expected: connect subscribes the quotable pairs, logs the skipped symbol once, ticks flow
- Actual: With a symbol the source cannot quote (BTCEUR, or BTCUSDC on source8) among INDEX_SYMBOLS, the source4, source5, source6 and source8 drivers return FeedError::Input from connect, so run stops that feed for every symbol; MKD-7 says the symbol is skipped with a warning (source7 already does). Also: the source6 error-frame log drops the refused topic, which the source puts in data.: connect returns FeedError::Input and the feed task ends

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-12.7.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-12.7 reruns the tests -->

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 2m: source4, source5, source6, source8 skip and warn an unquotable symbol (Input only when none is quotable); source6 error log carries the refused topic; 4 tests un-ignored. node_modules missing so pnpm gates:rust stopped at lint:names; clippy and fmt pass.
