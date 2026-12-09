---
title: OXB-12 More index price sources
id: OXB-12
kind: plan
priority: P1
owner:
specs: [MKD-1, MKD-2, MKD-3, MKD-5, MKD-7, MKD-8, MKD-9, MKD-14]
mode: coordinated
planBranch: plan/oxb-12
created: 2026-12-09
order: 12
updated: "2026-12-09"
---

# OXB-12 More index price sources

## Overview

The index price takes eight public sources instead of three, so one exchange's outage or bad
print cannot move or stop it, and it gains a quorum and a circuit breaker that freeze it (pausing
mark-dependent actions) when the sources disagree instead of publishing a doubtful price.

## Spec

[MKD-7..9 and MKD-14](/specs/oxbourse/market-data#external-feeds-and-index) (quote currency, registry and
weights, quorum, circuit breaker), written in this plan's first commit and compatible with
MKD-1..5; the feed-adapter table in the same page documents every source (the only place outside
`crates/infra/feeds` a source is named).

## Design

- One module per source under `crates/infra/feeds/src/`, behind its own feature, same shape as the
  existing drivers (`PriceFeed`, `decode`, fixture of recorded messages); no keys.
- Chosen (USDT-native books, JSON, keyless): Kraken (regulated, WS v2), Gate (simple JSON),
  KuCoin (deep USDT; REST token step), Crypto.com (large USDT volume; heartbeat reply), HTX (deep
  USDT; gzip frames). Not chosen, documented in the table: Bitfinex (thin USDt books), Coinbase
  and Bitstamp and Gemini (USD books; Coinbase market-data terms restrict index building), MEXC
  (Protocol Buffers only), CoinGecko / CoinPaprika (not real time, free plans not licensed for
  commercial use).
- Quote rule (MKD-7): an index takes only its own quote; USD sources stay out of USDT indexes until
  a basis rule is decided.
- `oxb_infra_index` gains weights, quorum and a breaker state machine on the same 250 ms grid,
  deterministic in replay.

## Sizing

Five driver modules (small, parallel, wave 1 with the index phase), one index change (medium,
opus: state machine and compatibility), one test phase (medium). Wave 1: OXB-12.1..12.6 in
parallel; wave 2: OXB-12.7. The drivers share only one line each in `feeds/src/lib.rs` and
`feeds/Cargo.toml`.

## Decisions

- Defaults keep MKD-2 behaviour: `INDEX_QUORUM=2` (1 fresh source = degraded), equal weights.
- Owner to confirm: USD-quoted sources stay out of USDT indexes (no USD/USDT basis yet); each
  operator reviews source API terms before enabling a source in production.

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-12.1](./phase-01-feed-driver-kraken-public-trades) | Feed driver: Kraken public trades | rust | sonnet | no | — |
| [OXB-12.2](./phase-02-feed-driver-gate-public-trades) | Feed driver: Gate public trades | rust | sonnet | no | — |
| [OXB-12.3](./phase-03-feed-driver-kucoin-public-trades) | Feed driver: KuCoin public trades | rust | sonnet | no | — |
| [OXB-12.4](./phase-04-feed-driver-crypto-com-public-trades) | Feed driver: Crypto.com public trades | rust | sonnet | no | — |
| [OXB-12.5](./phase-05-feed-driver-htx-public-trades) | Feed driver: HTX public trades | rust | sonnet | no | — |
| [OXB-12.6](./phase-06-index-quorum-weights-and-circuit-breaker) | Index quorum, weights and circuit breaker | rust | opus | no | — |
| [OXB-12.7](./phase-07-test-feed-contract-suites-for-new) | Test: feed contract suites for new drivers, quorum and breaker | test | opus | no | OXB-12.1, OXB-12.2, OXB-12.3, OXB-12.4, OXB-12.5, OXB-12.6, OXB-12.8 |
| [OXB-12.8](./phase-08-fix-feeds-skip-an-unquotable-symbol) | Fix: Feeds skip an unquotable symbol instead of stopping (MKD-7) | rust | sonnet | no | — |
<!-- phases:end -->

## Success criteria

- [ ] Eight drivers compile behind features and pass the contract suite on recorded messages (MKD-1, MKD-7).
- [ ] With defaults the index is unchanged for existing tests; weights, quorum and breaker behave per MKD-8, MKD-9 and MKD-14 in table and replay tests.

## Out of scope

- USD/USDT basis conversion; order-book (best bid/ask) sources; staff UI for the breaker (metrics only).

## Open questions

- USD vs USDT: keep separate indexes per quote (chosen) or add a basis source later?
- Terms of use per source for display of derived prices (operator responsibility, documented).
