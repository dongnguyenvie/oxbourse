---
title: "OXB-10 USDT-M perpetual futures v2: tiers, cross, hedge, ADL"
id: OXB-10
kind: plan
priority: P2
owner:
specs: [RSK-50, RSK-51, RSK-52, RSK-53]
mode: coordinated
planBranch:
created: 2026-12-09
order: 10
---

# OXB-10 USDT-M perpetual futures v2: tiers, cross, hedge, ADL

## Overview

Risk-limit tiers, cross margin, hedge mode and auto-deleveraging.

## Spec

Spec: `apps/specs/specs/oxbourse/` — RSK-50, RSK-51, RSK-52, RSK-53 and the rules each phase lists.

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

- ADL replaces the v1 reduce-only pause (RSK-22).

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-10.1](./phase-01-risk-limit-tiers-and-leverage-brackets) | Risk-limit tiers and leverage brackets | rust | opus | no | OXB-8.12 |
| [OXB-10.2](./phase-02-cross-margin) | Cross margin | rust | opus | no | OXB-10.1 |
| [OXB-10.3](./phase-03-hedge-mode-with-positionside) | Hedge mode with positionSide | rust | opus | no | OXB-10.1 |
| [OXB-10.4](./phase-04-adl-ranking-and-execution) | ADL ranking and execution | rust | opus | no | OXB-10.2 |
| [OXB-10.5](./phase-05-web-and-compat-api-margin-mode) | Web and compat API: margin mode, position mode, brackets, ADL rank | web | sonnet | no | OXB-10.2, OXB-10.3, OXB-10.4 |
| [OXB-10.6](./phase-06-test-v2-risk-tables-cross-liquidation) | Test: v2 risk tables, cross liquidation, ADL replay | test | opus | no | OXB-10.1, OXB-10.2, OXB-10.3, OXB-10.4, OXB-10.5 |
<!-- phases:end -->

## Success criteria

- [ ] <!-- observable result, rule IDs it proves -->

## Out of scope

-

## Open questions

-
