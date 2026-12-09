---
title: "OXB-9.19 Fix: Stats read the lead's personal account, not the portfolio's"
id: OXB-9.19
kind: phase
plan: OXB-9
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: oxb-9-19
blocked_by: []
fixes: OXB-9.11
specs: [CPY-1, CPY-20, CPY-30]
created: 2026-12-10
updated: "2026-12-10"
order: 19
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-9.19 Fix: Stats read the lead's personal account, not the portfolio's

Plan: [OXB-9](./plan) · found by [OXB-9.11](./phase-11-test-mirroring-idempotency-isolation-profit-share)

## Bug

- Failing test: crates/app/tests/copytrading_flows.rs stats_come_from_the_portfolio_account
- Expected: PnL, win rate, trading days and equity of the portfolio account's fills and ledger
- Actual: The stats job computes the public stats from the lead's personal futures account (copy_lead_portfolios.member_id: its fills and wallet equity) instead of the portfolio's own account keyed by the portfolio id, which CPY-73 requires (never the personal account) and where the lead's copied trades are (CPY-26, CPY-72); CPY-8 still names the lead's futures wallet and is updated with the fix: the lead's personal fills and wallet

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

- Found by OXB-9.11. Run: `TEST_DATABASE_URL=<migrated db> cargo test -p oxb_app --test copytrading_flows stats_come_from_the_portfolio_account -- --ignored`; un-ignore the tests that name only fixes now done. (also needs OXB-9.18). It passed locally with `self.stats.equity(portfolio)` and `self.stats.daily_facts(portfolio)` in `compute_stats_of`; update CPY-8 (it still names the lead's futures wallet) in the same commit.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: stats job reads the portfolio account (equity and fills keyed by portfolio id); CPY-8 updated; stats_come_from_the_portfolio_account un-ignored and passing
