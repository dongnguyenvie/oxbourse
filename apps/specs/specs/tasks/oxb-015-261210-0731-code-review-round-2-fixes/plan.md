---
title: OXB-15 Code review round 2 fixes
id: OXB-15
kind: plan
priority: P1
owner:
specs: [FUT-12, RSK-28, CPY-20, WAL-11, BIN-15, XAP-4, ADM-6, ENG-592]
mode: coordinated
planBranch:
created: 2026-12-10
order: 15
---

# OXB-15 Code review round 2 fixes

## Overview

Fixes from the round 2 code review of master at `44fa1344` (plans OXB-1 to OXB-12 and the round 1 fixes OXB-14; focus on wallet, futures v1 and v2, faucet, copy trading, binary, paper, more index sources and the OXB-14 refactors): 95 verified findings: 5 P0, 25 P1, 46 P2, 19 P3. Summary, systemic issues and owner decisions: [review](./review). Each phase holds its findings with file:line evidence, the expected behaviour and the rule.

## Spec

Rules each phase cites; the review changes behaviour only where the spec already asks for it, and every gap it closes is written into the spec in the same commit (ENG-531). Spec-only decisions: OXB-15.4 (margin at fill), OXB-15.28 (ENG-582), OXB-15.29 (paper demo rules).

## Design

One phase per module or concern, so workers in one wave never own the same file (`pnpm task check` reports no OXB-15 overlap). Money and concurrency phases are opus; module and web work sonnet; exact small fixes haiku. Phases in one module that share its spec file run in a chain (futures 15.1 → 15.5; web 15.17 → 15.22, which share `en.json` / `vi.json`). Contract phases (15.23 to 15.25) come after the behaviour fixes of their module and update the web callers of every shape they change.

## Sizing

Wave 1 (no blockers): 15.1, 15.6, 15.8, 15.10, 15.13, 15.14, 15.17, 15.29. The demo-video phases (P1 web: 15.17, 15.18, 15.19, 15.21) should land before OXB-13 records. Later waves follow `blocked_by`; structure (15.26, 15.27), docs (15.30) and style (15.31) run late because they touch many files; the test phase 15.32 runs last.

## Decisions

- Owner decisions from round 1 hold and are not re-ticketed: list operations keep `listFoo`; money tables TEXT + CHECK from `packages/core`; `oxb_app` wiring only; one OpenAPI tag per module, staff operations `admin-<owning module>`; step-up proof per session; push send side removed.
- ENG-582 (15.28, owner 2026-12-10): amend the rule, do not move about 80 files to repository traits. A use case may call its own module's `infra` free functions inside its transaction; those functions name no sqlx type (`check:structure`); such use cases are tested in the module's database suite, their pure steps in `domain/` (ENG-442).
- Open, for the owner (see [review](./review) *Decisions for the owner*): margin at fill (15.4), PAP-2/PAP-4 (15.29, withdrawn by the owner's decision), faucet credits after the faucet is switched off (15.11), copy suspension semantics (15.7).

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-15.1](./phase-01-futures-placement-an-unknown-append-keeps) | Futures placement: an unknown append keeps the hold; stale pending orders are swept | rust | opus | no | — |
| [OXB-15.2](./phase-02-futures-risk-service-a-liquidation-in) | Futures risk service: a liquidation in flight is never stuck; no lock across I/O | rust | opus | no | OXB-15.1 |
| [OXB-15.3](./phase-03-futures-funding-cross-payers-pay-from) | Futures funding: cross payers pay from available; a late mark step never skips funding | rust | opus | no | OXB-15.2 |
| [OXB-15.4](./phase-04-futures-orders-margin-at-fill-reduce) | Futures orders: margin at fill, reduce-only fires, OCO siblings, idempotent repeats | rust | opus | yes | OXB-15.1, OXB-15.3 |
| [OXB-15.5](./phase-05-futures-locks-one-lock-order-for) | Futures locks: one lock order for leverage, fills, funding and ADL; margin type vs hedge orders | rust | opus | no | OXB-15.1, OXB-15.3, OXB-15.4 |
| [OXB-15.6](./phase-06-copy-mirroring-adl-fills-close-retries) | Copy mirroring: ADL fills, close retries, max-loss pass, leverage failures | rust | opus | no | — |
| [OXB-15.7](./phase-07-copy-wallets-detached-wallets-pay-no) | Copy wallets: detached wallets pay no more share, suspension stops copying, sweeps wait for in-flight copies | rust | opus | no | OXB-15.6 |
| [OXB-15.8](./phase-08-wallet-chain-watch-exchange-sent-transfers) | Wallet chain watch: exchange-sent transfers are not deposits; reorg-stable deposit keys | rust | opus | no | — |
| [OXB-15.9](./phase-09-wallet-withdrawals-post-withdrawal-gas-a) | Wallet withdrawals: post withdrawal gas; a staff operation for stuck withdrawals | rust | opus | no | OXB-15.8 |
| [OXB-15.10](./phase-10-wallet-risk-flag-reads-trades-wallet) | Wallet risk flag reads trades; wallet alerts reach staff | rust | sonnet | no | — |
| [OXB-15.11](./phase-11-wallet-and-faucet-text-enums-demo) | Wallet and faucet: text enums, demo credits after the faucet, dead code | rust | sonnet | no | OXB-15.9 |
| [OXB-15.12](./phase-12-staff-access-one-audited-permission-check) | Staff access: one audited permission check; one step-up path; ports without logic | rust | sonnet | no | OXB-15.9, OXB-15.7 |
| [OXB-15.13](./phase-13-binary-exposure-per-book-one-failing) | Binary: exposure per book; one failing round does not stop settlement | rust | opus | no | — |
| [OXB-15.14](./phase-14-index-and-feeds-future-dated-ticks) | Index and feeds: future-dated ticks, overflow on feed input, candle range | rust | sonnet | no | — |
| [OXB-15.15](./phase-15-paper-market-maker-keys-unique-across) | Paper market-maker: keys unique across restarts, hard inventory limit, running position | rust | sonnet | no | OXB-15.13 |
| [OXB-15.16](./phase-16-rate-limits-on-every-native-order) | Rate limits on every native order operation; compat rate classes | rust | sonnet | no | OXB-15.1, OXB-15.13, OXB-15.35 |
| [OXB-15.17](./phase-17-web-spot-ticker-price-scale-rejected) | Web spot: ticker price scale, rejected orders | web | haiku | no | — |
| [OXB-15.18](./phase-18-web-futures-chart-open-orders-with) | Web futures: chart, open orders with cancel, nav link, live mark, order errors | web | sonnet | no | OXB-15.17 |
| [OXB-15.19](./phase-19-web-copy-desk-lead-positions-crash) | Web copy desk: lead positions crash, apply as lead, uncaught actions | web | sonnet | no | OXB-15.18 |
| [OXB-15.20](./phase-20-web-wallet-and-faucet-address-book) | Web wallet and faucet: address book, live balances, faucet limits, states and labels | web | sonnet | no | OXB-15.19 |
| [OXB-15.21](./phase-21-admin-futures-positions-margin-type-admin) | Admin: futures positions margin type, admin error copy, binary/faucet/markets pages | web | sonnet | no | OXB-15.20 |
| [OXB-15.22](./phase-22-web-shell-consistency-i18n-routes-home) | Web shell consistency: i18n routes, home links, binary store and live totals, dependencies | web | sonnet | no | OXB-15.21 |
| [OXB-15.23](./phase-23-copytrading-contract-camelcase-admin-operation-ids) | Copytrading contract: camelCase admin operation ids, problem responses, wrapped answers | rust | sonnet | no | OXB-15.6, OXB-15.7, OXB-15.16, OXB-15.19, OXB-15.12 |
| [OXB-15.24](./phase-24-futures-contract-problem-responses-wrapped-answers) | Futures contract: problem responses, wrapped answers, response names | rust | sonnet | no | OXB-15.1, OXB-15.2, OXB-15.4, OXB-15.5, OXB-15.16, OXB-15.18, OXB-15.21 |
| [OXB-15.25](./phase-25-wallet-faucet-binary-paper-contract-problem) | Wallet, faucet, binary, paper contract: problem responses and names; schema-names gate | rust | sonnet | no | OXB-15.23, OXB-15.24, OXB-15.9, OXB-15.12, OXB-15.13, OXB-15.20, OXB-15.22 |
| [OXB-15.26](./phase-26-oxb-app-adapters-stop-reading-other) | oxb_app adapters stop reading other modules' tables; check:structure scans crates/app | rust | opus | yes | OXB-15.6, OXB-15.7, OXB-15.23, OXB-15.24, OXB-15.13, OXB-15.15 |
| [OXB-15.27](./phase-27-shared-http-helpers-once-in-the) | Shared HTTP helpers once in the kernel; module error lists; paging bounds | rust | sonnet | no | OXB-15.25, OXB-15.26, OXB-15.2 |
| [OXB-15.28](./phase-28-decide-eng-582-for-use-cases) | Decide ENG-582 for use cases that call infra directly | spec | opus | yes | OXB-15.26 |
| [OXB-15.29](./phase-29-spec-paper-demo-rules-api-tag) | Spec: paper demo rules, API tag list, binary price window settings | spec | haiku | no | — |
| [OXB-15.30](./phase-30-docs-missing-paths-architecture-doc-adapter) | Docs: missing paths, architecture doc, adapter names, brand names in task files | docs | haiku | no | OXB-15.26 |
| [OXB-15.31](./phase-31-style-lint-allows-dead-fields-duplicate) | Style: lint allows, dead fields, duplicate enums, log fields, stale docs | rust | haiku | no | OXB-15.2, OXB-15.4, OXB-15.5, OXB-15.7, OXB-15.10, OXB-15.11, OXB-15.13, OXB-15.26, OXB-15.27 |
| [OXB-15.32](./phase-32-test-regressions-for-the-p0-and) | Test: regressions for the P0 and P1 fixes; workspace tests green | test | opus | no | OXB-15.1, OXB-15.2, OXB-15.3, OXB-15.4, OXB-15.5, OXB-15.6, OXB-15.7, OXB-15.8, OXB-15.9, OXB-15.10, OXB-15.11, OXB-15.12, OXB-15.13, OXB-15.14, OXB-15.15, OXB-15.16, OXB-15.17, OXB-15.18, OXB-15.19, OXB-15.20, OXB-15.21, OXB-15.22, OXB-15.23, OXB-15.24, OXB-15.25, OXB-15.26, OXB-15.27, OXB-15.28, OXB-15.29, OXB-15.30, OXB-15.31 |
| [OXB-15.33](./phase-33-candles-split-index-and-spot-streams) | Candles: separate index and spot-trade candle streams on the server; web drops the volume filter | rust | sonnet | no | — |
| [OXB-15.34](./phase-34-fix-core-enum-generator) | Generators: fix the core:enum generator | core | sonnet | no | — |
| [OXB-15.35](./phase-35-fix-spot-bearer-order-path-skips) | Fix: spot: bearer order path skips the consent check | rust | haiku | no | OXB-15.36 |
| [OXB-15.36](./phase-36-fix-compat-contract-suite-rate-limits) | Fix: compat: contract suite rate limits and stale-consent user data socket | rust | haiku | no | — |
| [OXB-15.37](./phase-37-test-the-generated-test-ticket-stubs) | Test: the generated test-ticket stubs left after OXB-15.32 | test | sonnet | no | OXB-15.32 |
| [OXB-15.38](./phase-38-faster-test-runs) | Faster test runs | rust | sonnet | no | — |
| [OXB-15.39](./phase-39-fix-trade-page-empty) | Fix empty market selector, price and chart on the Trade page | web | sonnet | no | — |
| [OXB-15.40](./phase-40-web-redesign-oxbourse-palette) | Web redesign: oxbourse palette, Home, Sign-in and Trade | web | opus | no | — |
| [OXB-15.41](./phase-41-deploy-fixes) | Deploy fixes | infra | sonnet | no | — |
| [OXB-15.42](./phase-42-redesign-follow-ups) | Redesign follow-ups | web | sonnet | no | OXB-15.40 |
| [OXB-15.43](./phase-43-demo-market-data-for-every-market) | Demo market data for every market | infra | sonnet | no | — |
| [OXB-15.44](./phase-44-mobile-ui-ux-audit-and-fixes) | Mobile UI/UX audit and fixes | web | opus | no | OXB-15.42 |
| [OXB-15.45](./phase-45-email-password-sign-in-for-demo) | Email + password sign-in for demo | rust | opus | no | — |
| [OXB-15.46](./phase-46-oxbourse-logo-and-favicon) | Oxbourse logo and favicon | web | sonnet | no | — |
| [OXB-15.47](./phase-47-mobile-follow-ups) | Mobile follow-ups | web | sonnet | no | OXB-15.44 |
| [OXB-15.48](./phase-48-full-width-layout-and-bottom-padding) | Full-width layout and bottom padding | web | sonnet | no | — |
| [OXB-15.49](./phase-49-smooth-order-book-and-live-panels) | Smooth order book and live panels | web | sonnet | no | OXB-15.47 |
| [OXB-15.50](./phase-50-thin-markets-chart-history-and-recent) | Thin markets: chart history and recent trades | web | sonnet | no | OXB-15.49 |
| [OXB-15.51](./phase-51-reconciliation-drift-on-futures-margin) | Reconciliation drift on futures margin | rust | opus | no | — |
| [OXB-15.52](./phase-52-one-buy-sell-entry-on-phone) | One Buy/Sell entry on phone trade pages | web | sonnet | no | — |
| [OXB-15.53](./phase-53-working-cluster-deploy-and-demo-script) | Working cluster deploy and demo script | infra | sonnet | no | — |
| [OXB-15.54](./phase-54-binary-chart-zoom) | Binary chart zoom | web | sonnet | no | — |
<!-- phases:end -->

## Success criteria

- [ ] <!-- observable result, rule IDs it proves -->

## Out of scope

-

## Open questions

-
