---
title: OXB-9 Copy trading on futures
id: OXB-9
kind: plan
priority: P2
owner:
specs: [CPY-1, CPY-20, CPY-30]
mode: coordinated
planBranch:
created: 2026-12-09
order: 9
---

# OXB-9 Copy trading on futures

## Overview

Lead traders and copiers on USDT-M perps: applications, public stats, copy wallets, the mirroring engine, profit sharing with a high-water mark, leaderboards and moderation.

## Spec

Spec: `apps/specs/specs/oxbourse/` — CPY-1, CPY-20, CPY-30 and the rules each phase lists.

## Design

<!-- Modules, models, operations, screens; which generators run. When several designs are real,
     2–3 options with trade-offs and the one chosen. Link the architecture docs, do not repeat them. -->

## Sizing

<!-- Size first, then the phases: list the units of work (modules, screens, operations, docs) with a
     rough size each; one phase = one unit a worker finishes in one sitting (one module or one
     vertical slice, not two). The phase count follows from this list, not from a fixed number. Note
     which units can run in parallel (waves of 3–4 workers) and which phase builds the generators and
     checks the others use. -->

## Decisions

- Futures first; spot copy is CPY-60, a later plan. Default profit share 10 % of realized net profit above the high-water mark.

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-9.1](./phase-01-module-copytrading-lead-applications-profiles-portfolio) | Module copytrading: lead applications, profiles, portfolio settings | rust | sonnet | no | OXB-8.7 |
| [OXB-9.2](./phase-02-copy-wallets-follow-unfollow-modes-and) | Copy wallets: follow, unfollow, modes and controls | rust | sonnet | no | OXB-9.1, OXB-3.5 |
| [OXB-9.3](./phase-03-mirroring-engine-service-sizing-idempotency-isolation) | Mirroring engine service: sizing, idempotency, isolation, sharding | rust | opus | no | OXB-9.2 |
| [OXB-9.4](./phase-04-profit-share-settlement-with-high-water) | Profit-share settlement with high-water mark | rust | opus | no | OXB-9.2 |
| [OXB-9.5](./phase-05-stats-job-and-leaderboard-operations) | Stats job and leaderboard operations | rust | sonnet | no | OXB-9.1 |
| [OXB-9.6](./phase-06-web-leaderboard-and-lead-trader-page) | Web: leaderboard and lead trader page | web | sonnet | no | OXB-9.5 |
| [OXB-9.7](./phase-07-web-follow-dialog-my-copies-lead) | Web: follow dialog, my copies, lead dashboard | web | sonnet | no | OXB-9.2, OXB-9.4 |
| [OXB-9.8](./phase-08-admin-lead-trader-moderation) | Admin: lead trader moderation | web | sonnet | no | OXB-9.1 |
| [OXB-9.9](./phase-09-copy-en-and-vi-text-for) | Copy: EN and VI text for copy trading | web | haiku | no | OXB-9.6, OXB-9.7 |
| [OXB-9.10](./phase-10-benchmark-mirroring-latency-for-1000-copiers) | Benchmark: mirroring latency for 1000 copiers | rust | sonnet | no | OXB-9.3, OXB-9.13 |
| [OXB-9.11](./phase-11-test-mirroring-idempotency-isolation-profit-share) | Test: mirroring idempotency, isolation, profit-share property tests | test | opus | no | OXB-9.1, OXB-9.2, OXB-9.3, OXB-9.4, OXB-9.5, OXB-9.6, OXB-9.7, OXB-9.8, OXB-9.9, OXB-9.10, OXB-9.15, OXB-9.16, OXB-9.17, OXB-9.18, OXB-9.19, OXB-9.20, OXB-9.21, OXB-9.22 |
| [OXB-9.12](./phase-12-lead-portfolio-trading-and-funding) | Lead portfolio trading and funding | rust | opus | no | OXB-9.3 |
| [OXB-9.13](./phase-13-fix-mirroring-p99-is-414-508) | Fix: Mirroring p99 is 414-508 ms for 1000 copiers; CPY-24 requires <= 200 ms | rust | opus | no | — |
| [OXB-9.14](./phase-14-copy-wallet-equity-and-pnl) | Copy wallet equity and PnL | rust | sonnet | no | OXB-9.7 |
| [OXB-9.15](./phase-15-fix-copy-wallet-ledger-account-name) | Fix: Copy wallet ledger account name violates ledger_accounts_system_name | rust | sonnet | no | — |
| [OXB-9.16](./phase-16-fix-follow-deadlocks-between-wallet-view) | Fix: Follow deadlocks between wallet_view available and held | rust | sonnet | no | — |
| [OXB-9.17](./phase-17-fix-fan-out-insert-misses-the) | Fix: Fan-out INSERT misses the slippage_bps value | rust | sonnet | no | — |
| [OXB-9.18](./phase-18-fix-stats-job-binds-naivedate-min) | Fix: Stats job binds NaiveDate::MIN, Postgres date out of range | rust | haiku | no | — |
| [OXB-9.19](./phase-19-fix-stats-read-the-lead-s) | Fix: Stats read the lead's personal account, not the portfolio's | rust | sonnet | no | — |
| [OXB-9.20](./phase-20-fix-mirroring-p99-on-the-real) | Fix: Mirroring p99 on the real ledger adapter misses CPY-24; bench seed broken | rust | opus | no | — |
| [OXB-9.21](./phase-21-fix-unbounded-fan-out-pass-exhausts) | Fix: Unbounded fan-out pass exhausts the pool with many portfolios | rust | sonnet | no | — |
| [OXB-9.22](./phase-22-fix-copy-mirroring-batches-are-cancelled) | Fix: copy mirroring batches are cancelled with their dispatcher | rust | haiku | no | — |
| [OXB-9.23](./phase-23-fix-a-mirror-batch-cancelled-after) | Fix: a mirror batch cancelled after its order is accepted replays with another plan and hits IDEMPOTENCY_CONFLICT | rust | opus | no | — |
<!-- phases:end -->

## Success criteria

- [ ] <!-- observable result, rule IDs it proves -->

## Out of scope

-

## Open questions

-
