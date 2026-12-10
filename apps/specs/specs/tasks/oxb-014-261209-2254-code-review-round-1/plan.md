---
title: OXB-14 Code review round 1 fixes
id: OXB-14
kind: plan
priority: P1
owner:
specs: [SEC-9, LED-20, SPT-14, ENG-592]
mode: coordinated
planBranch:
created: 2026-12-09
order: 14
---

# OXB-14 Code review round 1 fixes

## Overview

Fixes from the round 1 code review of master (plans OXB-1, 2, 3, 4, 7): 73 verified findings: 3 P0, 14 P1, 37 P2, 19 P3. Summary, systemic issues and owner decisions: [review](./review). Each phase holds its findings with file:line evidence, the expected behaviour and the rule.

## Spec

Rules each phase cites; the review changes behaviour only where the spec already asks for it, and every gap it closes is written into the spec in the same commit (ENG-531).

## Design

One phase per module or concern, so workers in one wave never own the same file (`pnpm task check` reports no overlap). Money and concurrency phases (OXB-14.1, .2, .4, .31) are opus; module work sonnet; exact small fixes haiku.

## Sizing

Wave 1 (no blockers): 14.1, 14.2, 14.4, 14.5, 14.7, 14.9, 14.10, 14.11, 14.12, 14.13, 14.21, 14.23, 14.28. Later waves follow `blocked_by`: contract renames (14.14 → 14.15 → 14.16) wait for the module fixes; the citation sweep 14.30 and the test phase 14.31 run last.

## Decisions

- Open, for the owner (see [review](./review) *Decisions for the owner*): ENG-64 list names, Postgres enums on money tables (OXB-14.18), the scope of `oxb_app` (OXB-14.20), admin tags.
- 2026-12-10 Scope of oxb_app (OXB-14.20): oxb_app stays wiring only (owner decision). ENG-580: no services group; a long-running service and every business or money rule live in the module that owns them (spot: trade_entry, ledger decoder, shard runner; marketdata: feeds, views, candles, index service; paper: mm-bot), handed to the process by that module. ENG-583: an adapter maps types and forwards only (no task, loop, event-log or table read, state), path app/src/adapters/<consumer>_<provider>.rs. ENG-584: app starts the services modules hand it. Code moves in OXB-14.40, OXB-14.41, OXB-14.42, OXB-14.43 (futures risk service from master); ENG-581 gains modules -> engines in OXB-14.40.

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-14.1](./phase-01-spot-placement-an-unknown-append-keeps) | Spot placement: an unknown append keeps the hold; stale pending orders are swept | rust | opus | no | — |
| [OXB-14.2](./phase-02-sec-9-email-otp-step-up) | SEC-9 email OTP step-up for API keys and security settings (API) | rust | opus | no | — |
| [OXB-14.3](./phase-03-web-step-up-otp-dialog-for) | Web: step-up OTP dialog for email change and identity unlink | web | sonnet | no | OXB-14.2, OXB-14.11 |
| [OXB-14.4](./phase-04-ledger-batch-lock-order-in-the) | Ledger: batch lock order in the writer and replay before the funds check | rust | opus | no | — |
| [OXB-14.5](./phase-05-api-keys-stop-working-when-the) | API keys stop working when the member is banned or suspended | rust | sonnet | no | — |
| [OXB-14.6](./phase-06-native-signed-v1-requests-and-order) | Native signed /v1 requests and order rate limits | rust | sonnet | no | OXB-14.5 |
| [OXB-14.7](./phase-07-market-data-service-run-feeds-index) | Market-data service: run feeds, index, candles and streams | rust | sonnet | no | — |
| [OXB-14.8](./phase-08-realtime-wire-shapes-trades-side-depth) | Realtime wire shapes: trades side, depth and ticker frames, private sequence | rust | sonnet | no | OXB-14.7, OXB-14.6 |
| [OXB-14.9](./phase-09-config-mm-log-format-and-otel) | Config: MM_*, LOG_FORMAT and OTEL read through the typed Config | rust | sonnet | no | — |
| [OXB-14.10](./phase-10-users-remove-the-withdrawn-member-directory) | Users: remove the withdrawn member directory; data export through the auth port | rust | sonnet | no | — |
| [OXB-14.11](./phase-11-web-spot-trade-idempotency-key-paging) | Web spot trade: idempotency key, paging poll, generated types, fee asset | web | sonnet | no | — |
| [OXB-14.12](./phase-12-web-spot-market-depth-resync-on) | Web spot market: depth resync on symbol switch, live last price, spread | web | sonnet | no | — |
| [OXB-14.13](./phase-13-web-session-server-routes-call-the) | Web session server routes call the generated auth services | web | sonnet | no | — |
| [OXB-14.14](./phase-14-spot-contract-wrapped-single-answers-markets) | Spot contract: wrapped single answers, markets list, unknown-symbol code, one busy check | rust | sonnet | no | OXB-14.1, OXB-14.6, OXB-14.8, OXB-14.11, OXB-14.12 |
| [OXB-14.15](./phase-15-contract-names-foobarrequest-response-across-modules) | Contract names FooBarRequest/Response across modules, shared paging helpers, gate | rust | sonnet | no | OXB-14.2, OXB-14.5, OXB-14.6, OXB-14.10, OXB-14.14, OXB-14.22, OXB-14.44 |
| [OXB-14.16](./phase-16-contract-per-operation-problem-responses-with) | Contract: per-operation problem responses with their codes | rust | sonnet | no | OXB-14.15 |
| [OXB-14.17](./phase-17-spec-consistency-order-202-answer-admin) | Spec consistency: order 202 answer, admin ledger operations, tags, list names, layout | spec | sonnet | no | OXB-14.6, OXB-14.8 |
| [OXB-14.18](./phase-18-ledger-migrations-drop-the-cross-module) | Ledger migrations: drop the cross-module FK; enum columns per ENG-104 | rust | sonnet | no | OXB-14.4 |
| [OXB-14.19](./phase-19-gates-table-ownership-member-id-columns) | Gates: table ownership, member_id columns, foreign keys | rust | sonnet | no | OXB-14.10, OXB-14.18 |
| [OXB-14.20](./phase-20-decide-the-scope-of-oxb-app) | Decide the scope of oxb_app: services, money rules and adapters | spec | opus | yes | OXB-14.1, OXB-14.7, OXB-14.14, OXB-14.18 |
| [OXB-14.21](./phase-21-reconciliation-drift-raises-a-staff-alert) | Reconciliation drift raises a staff alert | rust | sonnet | no | — |
| [OXB-14.22](./phase-22-consent-gate-on-exchange-operations) | Consent gate on exchange operations | rust | sonnet | no | OXB-14.2, OXB-14.6 |
| [OXB-14.23](./phase-23-exposure-internal-metrics-staff-only-generic) | Exposure: internal /metrics, staff-only generic upload | rust | haiku | no | — |
| [OXB-14.24](./phase-24-observability-request-and-job-spans-typed) | Observability: request and job spans, typed library errors, log field names | rust | sonnet | no | OXB-14.9, OXB-14.16, OXB-14.23 |
| [OXB-14.25](./phase-25-module-errors-and-discarded-results) | Module errors and discarded results | rust | sonnet | no | OXB-14.14, OXB-14.15, OXB-14.21 |
| [OXB-14.26](./phase-26-demo-leftovers-from-the-oxb-1) | Demo leftovers from the OXB-1 strip | rust | haiku | no | OXB-14.24, OXB-14.45 |
| [OXB-14.27](./phase-27-matching-engine-refuses-a-zero-price) | Matching engine refuses a zero price | rust | haiku | no | OXB-14.1, OXB-14.14 |
| [OXB-14.28](./phase-28-web-admin-tables-keyboard-reachable-rows) | Web admin tables: keyboard-reachable rows | web | haiku | no | — |
| [OXB-14.29](./phase-29-test-layout-shared-fakes-db-tests) | Test layout: shared fakes, DB tests in tests/, redundant lint allows | test | sonnet | no | OXB-14.25, OXB-14.26, OXB-14.47 |
| [OXB-14.30](./phase-30-rule-citations-undefined-and-withdrawn-ids) | Rule citations: undefined and withdrawn ids | docs | haiku | OXB-14.1, OXB-14.2, OXB-14.4, OXB-14.5, OXB-14.6, OXB-14.7, OXB-14.8, OXB-14.9, OXB-14.10, OXB-14.14, OXB-14.15, OXB-14.16, OXB-14.17, OXB-14.18, OXB-14.20, OXB-14.21, OXB-14.22, OXB-14.24, OXB-14.25, OXB-14.26, OXB-14.29, OXB-14.40, OXB-14.41, OXB-14.42, OXB-14.43, OXB-14.48, OXB-14.49 |
| [OXB-14.31](./phase-31-test-regressions-for-the-p0-and) | Test: regressions for the P0 and P1 fixes | test | opus | no | OXB-14.1, OXB-14.2, OXB-14.3, OXB-14.4, OXB-14.5, OXB-14.6, OXB-14.7, OXB-14.8, OXB-14.9, OXB-14.10, OXB-14.11, OXB-14.12, OXB-14.13, OXB-14.35, OXB-14.36, OXB-14.46 |
| [OXB-14.32](./phase-32-spot-a-late-delivered-place-command) | Spot: a late-delivered place command must never rest after the sweep released its hold | rust | opus | no | OXB-14.1 |
| [OXB-14.33](./phase-33-spot-market-candles-from-trades) | Spot market candles from trades | rust | sonnet | no | OXB-14.7 |
| [OXB-14.34](./phase-34-fix-files-staff-confirm-their-own) | Fix: files: staff confirm their own presigned upload | rust | sonnet | no | — |
| [OXB-14.35](./phase-35-fix-seed-reads-mm-member-id) | Fix: seed reads MM_MEMBER_ID through the typed Config | rust | haiku | no | — |
| [OXB-14.36](./phase-36-fix-index-grid-is-not-starved) | Fix: index grid is not starved by always-ready ticks | rust | haiku | no | — |
| [OXB-14.37](./phase-37-wallet-faucet-asset-port) | wallet and faucet read the asset registry through a port | rust | sonnet | no | — |
| [OXB-14.38](./phase-38-fix-run-shutdown-dead-db) | run test shutdown passes the budget on a dead database | rust | sonnet | no | — |
| [OXB-14.39](./phase-39-wallet-faucet-domain-errors) | wallet and faucet errors from domain/errors.rs | rust | haiku | no | — |
| [OXB-14.40](./phase-40-spot-owns-posting-rule-and-shard) | Spot owns the trade posting rule and the matching shard runner | rust | opus | no | OXB-14.19, OXB-14.20, OXB-14.27, OXB-14.32 |
| [OXB-14.41](./phase-41-marketdata-owns-feeds-views-and-index) | Market-data module owns its feeds, views, candles and index service | rust | sonnet | no | OXB-14.40, OXB-14.33 |
| [OXB-14.42](./phase-42-paper-owns-the-market-maker-bot) | Paper module owns the market-maker bot | rust | sonnet | no | OXB-14.9, OXB-14.40 |
| [OXB-14.43](./phase-43-futures-owns-the-risk-service) | Futures module owns the risk service: mark, funding and liquidation loops | rust | opus | no | OXB-14.40, OXB-14.41 |
| [OXB-14.44](./phase-44-fix-admin-module-operations-carry-the) | Fix: admin module operations carry the admin tag | api | haiku | no | — |
| [OXB-14.45](./phase-45-fix-demo-leftovers-remove-the-chat) | Fix: demo leftovers: remove the chat push path and unused no-op providers | rust | haiku | no | — |
| [OXB-14.46](./phase-46-fix-depth-test-shard-wiring-and) | Fix: depth test shard wiring and ledger account reader | rust | opus | no | — |
| [OXB-14.47](./phase-47-fix-test-layout-move-the-remaining) | Fix: test layout: move the remaining DB tests out of src/ | rust | haiku | no | OXB-14.50 |
| [OXB-14.48](./phase-48-fix-gates-gen-check-schema-names) | Fix: gates: gen:check schema names and task check review.md | infra | haiku | no | — |
| [OXB-14.49](./phase-49-fix-check-strip-reports-51-leftovers) | Fix: check:strip reports 51 leftovers | docs | sonnet | no | — |
| [OXB-14.50](./phase-50-fix-flows-suite-a-database-per) | Fix: flows suite: a database per test | rust | haiku | no | — |
<!-- phases:end -->

## Success criteria

- [ ] <!-- observable result, rule IDs it proves -->

## Out of scope

-

## Open questions

-
