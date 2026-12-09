---
title: OXB-5 Binary options MVP
id: OXB-5
kind: plan
priority: P0
owner:
specs: [BIN-1, BIN-12, PAP-1]
mode: coordinated
planBranch:
created: 2026-12-09
order: 5
---

# OXB-5 Binary options MVP

## Overview

Up/Down rounds of 1m and 5m on the index price with fixed payout, paper funds, the binary screen and the staff pages: the first release.

## Spec

Spec: `apps/specs/specs/oxbourse/` — BIN-1, BIN-12, PAP-1 and the rules each phase lists.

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

- Payout 85 % default, tie refunds (EXC-96); void round refunds when the index is missing (BIN-14).

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-5.1](./phase-01-migrations-and-module-skeleton-binary-symbols) | Migrations and module skeleton: binary symbols, rounds, orders | rust | sonnet | no | OXB-3.1 |
| [OXB-5.2](./phase-02-round-scheduler-utc-aligned-open-lock) | Round scheduler: UTC-aligned open, lock, settle with index ticks | rust | opus | no | OXB-5.1, OXB-4.5 |
| [OXB-5.3](./phase-03-placebinaryorder-limits-exposure-stake-entry-to) | placeBinaryOrder: limits, exposure, stake entry to the pool | rust | opus | no | OXB-5.1, OXB-3.3 |
| [OXB-5.4](./phase-04-settlement-win-lose-tie-void-idempotent) | Settlement: win, lose, tie, void, idempotent resume | rust | opus | no | OXB-5.2, OXB-5.3 |
| [OXB-5.5](./phase-05-operations-and-realtime-binaryrounds-mybinaryorders-binary) | Operations and realtime: binaryRounds, myBinaryOrders, binary.round, binary.order | rust | sonnet | no | OXB-5.4 |
| [OXB-5.6](./phase-06-paper-book-faucet-reset-paper-mode) | Paper book: faucet, reset, paper mode for binary | rust | sonnet | no | OXB-3.3 |
| [OXB-5.7](./phase-07-web-binary-trading-screen) | Web: binary trading screen | web | sonnet | no | OXB-5.5, OXB-4.8 |
| [OXB-5.8](./phase-08-admin-binary-symbols-rounds-and-pool) | Admin: binary symbols, rounds and pool P&L | web | sonnet | no | OXB-5.5 |
| [OXB-5.9](./phase-09-copy-en-and-vi-text-for) | Copy: EN and VI text for binary and wallet screens | web | haiku | no | OXB-5.7 |
| [OXB-5.10](./phase-10-test-settlement-table-tests-replay-pool) | Test: settlement table tests, replay, pool conservation | test | opus | no | OXB-5.1, OXB-5.2, OXB-5.3, OXB-5.4, OXB-5.5, OXB-5.6, OXB-5.7, OXB-5.8, OXB-5.9, OXB-5.11 |
| [OXB-5.11](./phase-11-fix-paper-reset-ignores-open-paper) | Fix: Paper reset ignores open paper binary stakes | rust | opus | no | — |
<!-- phases:end -->

## Success criteria

- [ ] <!-- observable result, rule IDs it proves -->

## Out of scope

-

## Open questions

-
