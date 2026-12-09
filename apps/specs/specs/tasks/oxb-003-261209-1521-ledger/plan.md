---
title: OXB-3 Ledger and asset registry
id: OXB-3
kind: plan
priority: P0
owner:
specs: [LED-1, LED-3, WAL-2]
mode: coordinated
planBranch:
created: 2026-12-09
order: 3
---

# OXB-3 Ledger and asset registry

## Overview

Double-entry append-only ledger in Postgres with holds, idempotency, transfers between a member's wallets, the multi-asset registry, reconciliation, and the wallet and staff pages.

## Spec

Spec: `apps/specs/specs/oxbourse/` — LED-1, LED-3, WAL-2 and the rules each phase lists.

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

- Balances keyed by (member, asset, wallet type, sub-balance); postings partitioned by month; reconciliation alerts and never auto-corrects (LED-50).

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-3.1](./phase-01-migrations-assets-asset-networks-ledger-accounts) | Migrations: assets, asset_networks, ledger accounts, entries, postings (partitioned), balances, conservation trigger | rust | opus | no | OXB-2.8 |
| [OXB-3.2](./phase-02-module-assets-registry-reads-cache-with) | Module assets: registry reads, cache with assets.changed event, seed of ETH, USDT, USDC, BTC | rust | sonnet | no | OXB-3.1 |
| [OXB-3.3](./phase-03-module-ledger-domain-post-entry-balance) | Module ledger domain: post entry, balance cache, holds, insufficient funds | rust | opus | no | OXB-3.1 |
| [OXB-3.4](./phase-04-ledger-idempotency-keys-and-the-ledger) | Ledger idempotency keys and the ledger-writer batch consumer of engine events | rust | opus | no | OXB-3.3, OXB-2.9 |
| [OXB-3.5](./phase-05-operations-balances-ledger-history-createtransfer-between) | Operations: balances, ledger history, createTransfer between own wallets | rust | sonnet | no | OXB-3.3, OXB-3.4 |
| [OXB-3.6](./phase-06-reconciliation-job-and-ledger-metrics) | Reconciliation job and ledger metrics | rust | opus | no | OXB-3.3 |
| [OXB-3.7](./phase-07-partition-maintenance-job) | Partition maintenance job | rust | sonnet | no | OXB-3.1 |
| [OXB-3.8](./phase-08-web-wallet-balances-and-transfer-dialog) | Web: wallet balances and transfer dialog | web | sonnet | no | OXB-3.5 |
| [OXB-3.9](./phase-09-admin-assets-and-networks-pages) | Admin: assets and networks pages | web | sonnet | no | OXB-3.2 |
| [OXB-3.10](./phase-10-admin-ledger-browser-reconciliation-runs-four) | Admin: ledger browser, reconciliation runs, four-eyes adjustments | web | sonnet | no | OXB-3.5, OXB-3.6 |
| [OXB-3.11](./phase-11-test-ledger-conservation-property-tests-and) | Test: ledger conservation property tests and idempotency replay | test | opus | no | OXB-3.1, OXB-3.2, OXB-3.3, OXB-3.4, OXB-3.5, OXB-3.6, OXB-3.7, OXB-3.8, OXB-3.9, OXB-3.10, OXB-3.12, OXB-3.13 |
| [OXB-3.12](./phase-12-fix-partitions-unguarded-against-truncate-until) | Fix: Partitions unguarded against TRUNCATE until the first maintenance run | rust | opus | no | — |
| [OXB-3.13](./phase-13-fix-isolate-ledger-reconcile) | Fix: isolate ledger_reconcile | test | haiku | no | — |
<!-- phases:end -->

## Success criteria

- [ ] <!-- observable result, rule IDs it proves -->

## Out of scope

-

## Open questions

-
