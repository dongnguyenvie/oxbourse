---
title: OXB-8 USDT-M perpetual futures v1
id: OXB-8
kind: plan
priority: P1
owner:
specs: [FUT-1, RSK-1, RSK-20, RSK-30]
mode: coordinated
planBranch:
created: 2026-12-09
order: 8
---

# OXB-8 USDT-M perpetual futures v1

## Overview

One-way isolated perps with market, limit, stop and TP/SL orders, mark price, liquidation into the insurance fund and 8h funding.

## Spec

Spec: `apps/specs/specs/oxbourse/` — FUT-1, RSK-1, RSK-20, RSK-30 and the rules each phase lists.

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

- v1 pauses a symbol to reduce-only when the insurance fund cannot cover (RSK-22).

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-8.1](./phase-01-crate-oxb-engine-risk-positions-entry) | Crate oxb_engine_risk: positions, entry price, realized and unrealized PnL | rust | opus | no | OXB-2.8 |
| [OXB-8.2](./phase-02-mark-price-ema-basis-cap-publish) | Mark price: EMA basis, cap, publish | rust | opus | no | OXB-8.1, OXB-4.5 |
| [OXB-8.3](./phase-03-margin-order-margin-leverage-add-remove) | Margin: order margin, leverage, add/remove margin, free collateral | rust | opus | no | OXB-8.1 |
| [OXB-8.4](./phase-04-perp-orders-on-matching-reduce-only) | Perp orders on matching: reduce-only, stop, TP/SL triggers | rust | opus | no | OXB-8.3, OXB-7.3 |
| [OXB-8.5](./phase-05-liquidation-and-insurance-fund) | Liquidation and insurance fund | rust | opus | no | OXB-8.2, OXB-8.3, OXB-8.4 |
| [OXB-8.6](./phase-06-funding-premium-sampling-rate-payments) | Funding: premium sampling, rate, payments | rust | opus | no | OXB-8.2 |
| [OXB-8.7](./phase-07-native-futures-operations-and-private-streams) | Native futures operations and private streams | rust | sonnet | no | OXB-8.4, OXB-8.5, OXB-8.6 |
| [OXB-8.8](./phase-08-compat-api-futures-surface) | Compat API futures surface | rust | sonnet | no | OXB-8.7, OXB-7.8 |
| [OXB-8.9](./phase-09-web-futures-order-form-with-leverage) | Web: futures order form with leverage and TP/SL | web | sonnet | no | OXB-8.7 |
| [OXB-8.10](./phase-10-web-positions-tab-liquidation-price-close) | Web: positions tab, liquidation price, close and margin dialogs | web | sonnet | no | OXB-8.7 |
| [OXB-8.11](./phase-11-admin-risk-pages-insurance-fund-funding) | Admin: risk pages, insurance fund, funding history | web | sonnet | no | OXB-8.7 |
| [OXB-8.12](./phase-12-test-pnl-margin-liquidation-funding-tables) | Test: PnL, margin, liquidation, funding tables, conservation, replay | test | opus | no | OXB-8.1, OXB-8.2, OXB-8.3, OXB-8.4, OXB-8.5, OXB-8.6, OXB-8.7, OXB-8.8, OXB-8.9, OXB-8.10, OXB-8.11, OXB-8.14, OXB-8.15, OXB-8.16 |
| [OXB-8.13](./phase-13-risk-service-loop-mark-funding-liquidation) | Risk service loop: mark, funding, liquidation wiring | rust | opus | no | OXB-8.7 |
| [OXB-8.14](./phase-14-fix-mark-ema-restore-before-the) | Fix: Mark EMA restore before the first basis sample | rust | sonnet | no | — |
| [OXB-8.15](./phase-15-fix-rsk-22-pause-on-fund) | Fix: RSK-22 pause on fund shortfalls outside liquidation | rust | opus | no | — |
| [OXB-8.16](./phase-16-fix-pnl-account-name-for-perp) | Fix: pnl account name for perp symbols over 12 characters | rust | sonnet | no | — |
| [OXB-8.17](./phase-17-trigger-orders-stop-stop-limit-tp) | Trigger orders (stop, stop-limit, TP/SL) and futures depth | rust | opus | no | OXB-8.9 |
<!-- phases:end -->

## Success criteria

- [ ] <!-- observable result, rule IDs it proves -->

## Out of scope

-

## Open questions

-
