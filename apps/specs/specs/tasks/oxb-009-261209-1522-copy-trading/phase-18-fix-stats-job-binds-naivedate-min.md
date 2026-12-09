---
title: "OXB-9.18 Fix: Stats job binds NaiveDate::MIN, Postgres date out of range"
id: OXB-9.18
kind: phase
plan: OXB-9
status: done
area: rust
model: haiku
brainstorm: no
priority: P2
owner:
branch:
blocked_by: []
fixes: OXB-9.11
specs: [CPY-1, CPY-20, CPY-30]
created: 2026-12-10
updated: "2026-12-10"
order: 18
finished: "2026-12-10"
---

# OXB-9.18 Fix: Stats job binds NaiveDate::MIN, Postgres date out of range

Plan: [OXB-9](./plan) · found by [OXB-9.11](./phase-11-test-mirroring-idempotency-isolation-profit-share)

## Bug

- Failing test: crates/app/tests/copytrading_flows.rs compute_stats_is_idempotent_with_the_copy_book
- Expected: four copy_lead_stats rows per portfolio, the job Ok
- Actual: The stats job fails for every portfolio: compute_stats_of reads the equity series with infra::equity_since(.., chrono::NaiveDate::MIN), which Postgres refuses (22008 date out of range), so copy_lead_stats is never written and the leaderboard stays empty (CPY-8, CPY-42): Retry(N portfolios failed), pg: date out of range on SELECT day, equity FROM copy_lead_equity_daily

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-9.11.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-9.11 reruns the tests -->

## Notes

- Found by OXB-9.11. Run: `TEST_DATABASE_URL=<migrated db> cargo test -p oxb_app --test copytrading_flows compute_stats_is_idempotent_with_the_copy_book -- --ignored`; un-ignore the tests that name only fixes now done. Validated locally with `1970-01-01` as the lower bound.

## Log

- 2026-12-10 todo → done: equity_since lower bound is the Unix epoch date
