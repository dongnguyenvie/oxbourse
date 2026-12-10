---
title: "OXB-14.49 Fix: check:strip reports 51 leftovers"
id: OXB-14.49
kind: phase
plan: OXB-14
status: done
area: docs
model: sonnet
brainstorm: no
priority: P1
owner:
branch:
blocked_by: []
fixes: OXB-14.30
specs: [ENG-561, MKD-1, MKD-28, XUI-2]
created: 2026-12-10
updated: "2026-12-10"
order: 49
finished: "2026-12-10"
---

# OXB-14.49 Fix: check:strip reports 51 leftovers

Plan: [OXB-14](./plan) · found by [OXB-14.30](./phase-30-rule-citations-undefined-and-withdrawn-ids)

## Bug

- Failing check: `pnpm check:strip` (ENG-561).
- Expected: 0 leftovers in the failing groups.
- Actual: 51 hits of the term `subscription` in 14 files.

## Files owned

- Modify: `scripts/strip-terms.mjs`

## Steps

1. All 51 hits are the exchange's own subscriptions (an upstream price feed, a market stream),
   none the removed store-subscriptions module, so nothing is deleted.
2. Each is allowed in `ALLOW` with the rule that needs it (MKD-1, MKD-20, MKD-28, XUI-2, XUI-8),
   matching only that wording, so another demo term in the same file still fails.

## Gates

- [x] `pnpm check:strip`, `pnpm gates:rust`, `pnpm gates:web`, `pnpm check:api:web`,
  `pnpm lint:spec`, `cargo test --workspace` on Postgres.

## Notes

`cargo test --workspace` on Postgres has one intermittent failure outside this change:
`files_support_notifications_flows` `listeners_drop_tokens_and_are_idempotent_on_replay`
("timed out: all dropped"). It passes alone (6 of 6) and fails at times beside the suite's other
tests.

## Log

- 2026-12-10 todo → done: all 51 hits are the exchange's own subscriptions; allowed with their rules
