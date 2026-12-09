---
title: "OXB-7 Spot: matching engine, trading API and spot screen"
id: OXB-7
kind: plan
priority: P1
owner:
specs: [SPT-1, SPT-4, EXC-22, XAP-30]
mode: coordinated
planBranch:
created: 2026-12-09
order: 7
---

# OXB-7 Spot: matching engine, trading API and spot screen

## Overview

Price-time priority CLOB per symbol in a sharded, event-sourced matching service with snapshots, the native and compat APIs, the spot screen and the market-maker bot.

## Spec

Spec: `apps/specs/specs/oxbourse/` — SPT-1, SPT-4, EXC-22, XAP-30 and the rules each phase lists.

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

- One thread per symbol book; compat API on the widespread path layout (EXC-100).

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-7.1](./phase-01-crate-oxb-engine-matching-order-book) | Crate oxb_engine_matching: order book, price levels, O(1) cancel | rust | opus | no | OXB-2.8 |
| [OXB-7.2](./phase-02-matching-limit-market-ioc-fok-post) | Matching: limit, market, IOC, FOK, post-only, self-trade prevention, fees | rust | opus | no | OXB-7.1 |
| [OXB-7.3](./phase-03-matching-service-shards-command-event-streams) | Matching service: shards, command/event streams, snapshot and replay, backpressure | rust | opus | no | OXB-7.2, OXB-2.9 |
| [OXB-7.4](./phase-04-ledger-writer-trades-to-entries-hold) | Ledger-writer: trades to entries, hold release | rust | opus | no | OXB-7.2, OXB-3.4 |
| [OXB-7.5](./phase-05-order-gateway-validation-filters-holds-native) | Order gateway: validation filters, holds, native order operations | rust | sonnet | no | OXB-7.3, OXB-3.3 |
| [OXB-7.6](./phase-06-public-depth-trades-and-ticker-from) | Public depth, trades and ticker from engine events | rust | sonnet | no | OXB-7.3, OXB-4.7 |
| [OXB-7.7](./phase-07-api-keys-with-hmac-signing-and) | API keys with HMAC signing and rate limits | rust | sonnet | no | OXB-2.10 |
| [OXB-7.8](./phase-08-compat-api-spot-surface-and-user) | Compat API spot surface and user data stream | rust | sonnet | no | OXB-7.5, OXB-7.7 |
| [OXB-7.9](./phase-09-web-order-book-and-trades-panels) | Web: order book and trades panels | web | sonnet | no | OXB-7.6 |
| [OXB-7.10](./phase-10-web-spot-order-form-and-open) | Web: spot order form and open orders and history tabs | web | sonnet | no | OXB-7.5 |
| [OXB-7.11](./phase-11-admin-markets-halt-and-resume) | Admin: markets, halt and resume | web | sonnet | no | OXB-7.5 |
| [OXB-7.12](./phase-12-market-maker-bot-service) | Market-maker bot service | rust | sonnet | no | OXB-7.8 |
| [OXB-7.13](./phase-13-benchmarks-criterion-matching-targets) | Benchmarks: criterion matching targets | rust | sonnet | no | OXB-7.2 |
| [OXB-7.14](./phase-14-test-book-property-tests-replay-determinism) | Test: book property tests, replay determinism, compat contract with a ccxt client | test | opus | no | OXB-7.1, OXB-7.2, OXB-7.3, OXB-7.4, OXB-7.5, OXB-7.6, OXB-7.7, OXB-7.8, OXB-7.9, OXB-7.10, OXB-7.11, OXB-7.12, OXB-7.13, OXB-7.17, OXB-7.18, OXB-7.19 |
| [OXB-7.15](./phase-15-admin-mm-kill-switch-xad-22) | Admin MM kill-switch (XAD-22) and dev seed funding the system:mm member | rust | sonnet | no | — |
| [OXB-7.16](./phase-16-private-order-trade-balance-realtime-frames) | Private order/trade/balance realtime frames for spot tabs and nav link to the spot screen | web | sonnet | no | — |
| [OXB-7.17](./phase-17-fix-seeded-btcusdt-sizes-make-no) | Fix: Seeded BTCUSDT sizes make no whole engine units | rust | sonnet | no | — |
| [OXB-7.18](./phase-18-fix-compat-error-texts-and-2015) | Fix: Compat error texts and -2015 status for ccxt clients | rust | sonnet | no | — |
| [OXB-7.19](./phase-19-fix-listen-key-calls-refuse-the) | Fix: Listen key calls refuse the ccxt client's unsigned form | rust | opus | no | — |
<!-- phases:end -->

## Success criteria

- [ ] <!-- observable result, rule IDs it proves -->

## Out of scope

-

## Open questions

-
