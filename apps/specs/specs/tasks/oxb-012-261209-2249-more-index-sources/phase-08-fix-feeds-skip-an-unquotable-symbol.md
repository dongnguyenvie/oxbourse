---
title: "OXB-12.8 Fix: Feeds skip an unquotable symbol instead of stopping (MKD-7)"
id: OXB-12.8
kind: phase
plan: OXB-12
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P1
owner:
branch:
blocked_by: []
fixes: OXB-12.7
specs: [MKD-1, MKD-2, MKD-3, MKD-5, MKD-7, MKD-8, MKD-9, MKD-14]
created: 2026-12-09
updated: 2026-12-09
order: 8
---

# OXB-12.8 Fix: Feeds skip an unquotable symbol instead of stopping (MKD-7)

Plan: [OXB-12](./plan) · found by [OXB-12.7](./phase-07-test-feed-contract-suites-for-new)

## Bug

- Failing test: cargo test -p oxb_infra_feeds --all-features unquotable_symbol_is_skipped_not_fatal -- --include-ignored
- Expected: connect subscribes the quotable pairs, logs the skipped symbol once, ticks flow
- Actual: With a symbol the source cannot quote (BTCEUR, or BTCUSDC on htx) among INDEX_SYMBOLS, the kraken, gate, kucoin and htx drivers return FeedError::Input from connect, so run stops that feed for every symbol; MKD-7 says the symbol is skipped with a warning (cryptocom already does). Also: the kucoin error-frame log drops the refused topic, which the source puts in data.: connect returns FeedError::Input and the feed task ends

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
