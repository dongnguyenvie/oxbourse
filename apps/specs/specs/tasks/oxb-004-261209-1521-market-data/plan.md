---
title: "OXB-4 Market data: feeds, index price, candles and fan-out"
id: OXB-4
kind: plan
priority: P0
owner:
specs: [MKD-1, MKD-2, MKD-21]
mode: coordinated
planBranch:
created: 2026-12-09
order: 4
---

# OXB-4 Market data: feeds, index price, candles and fan-out

## Overview

Public exchange feeds into a median index price, candles and depth from internal events, and WebSocket fan-out with conflation and backpressure.

## Spec

Spec: `apps/specs/specs/oxbourse/` — MKD-1, MKD-2, MKD-21 and the rules each phase lists.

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

- Index = median of fresh sources with outlier exclusion (MKD-2, MKD-3); slow clients conflated then disconnected (MKD-21).

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-4.1](./phase-01-crate-oxb-infra-feeds-pricefeed-trait) | Crate oxb_infra_feeds: PriceFeed trait, reconnect, replay driver | rust | sonnet | no | OXB-2.9 |
| [OXB-4.2](./phase-02-feed-driver-first-public-exchange-stream) | Feed driver: first public exchange stream | rust | sonnet | no | OXB-4.1 |
| [OXB-4.3](./phase-03-feed-driver-second-public-exchange-stream) | Feed driver: second public exchange stream | rust | sonnet | no | OXB-4.1 |
| [OXB-4.4](./phase-04-feed-driver-third-public-exchange-stream) | Feed driver: third public exchange stream | rust | sonnet | no | OXB-4.1 |
| [OXB-4.5](./phase-05-index-aggregator-service-median-staleness-outliers) | Index aggregator service: median, staleness, outliers, degraded flag, index events | rust | opus | no | OXB-4.1 |
| [OXB-4.6](./phase-06-candles-and-public-trades-store-and) | Candles and public trades store and candles operation | rust | sonnet | no | OXB-4.5 |
| [OXB-4.7](./phase-07-realtime-fan-out-public-streams-per) | Realtime fan-out: public streams, per-client bounded queues, conflation, slow-client close | rust | opus | no | OXB-2.10 |
| [OXB-4.8](./phase-08-web-chart-component-on-lightweight-charts) | Web: chart component on lightweight-charts with realtime candles | web | sonnet | no | OXB-4.6, OXB-4.7 |
| [OXB-4.9](./phase-09-test-index-replay-determinism-and-fan) | Test: index replay determinism and fan-out load test | test | sonnet | no | OXB-4.2, OXB-4.3, OXB-4.4, OXB-4.5, OXB-4.6, OXB-4.7, OXB-4.8, OXB-4.11, OXB-4.12 |
| [OXB-4.10](./phase-10-anonymous-public-stream-sockets-on-v1) | Anonymous public-stream sockets on /v1/realtime (XAP-20) with per-IP connection caps | rust | sonnet | no | OXB-4.7 |
| [OXB-4.11](./phase-11-fix-realtime-pub-sub-lag-drops) | Fix: Realtime: pub/sub lag drops stream frames without a gap | rust | opus | no | — |
| [OXB-4.12](./phase-12-fix-index-grid-ceil-overflow-on) | Fix: Index: grid_ceil overflow on extreme timestamps | rust | sonnet | no | — |
<!-- phases:end -->

## Success criteria

- [ ] <!-- observable result, rule IDs it proves -->

## Out of scope

-

## Open questions

-
