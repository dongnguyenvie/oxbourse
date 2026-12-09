---
title: "OXB-2 Phase 0: tooling, no-secrets, open-source hygiene and scale foundations"
id: OXB-2
kind: plan
priority: P0
owner:
specs: [SEC-1, OSS-1, EXC-21, OBS-1]
mode: coordinated
planBranch:
created: 2026-12-09
order: 2
---

# OXB-2 Phase 0: tooling, no-secrets, open-source hygiene and scale foundations

## Overview

Before any money code: secret guards, community and licence files, Rust quality gates, observability, the money types, the event log and a cluster-ready runtime with an outbox, and the one-command demo compose.

## Spec

Spec: `apps/specs/specs/oxbourse/` — SEC-1, OSS-1, EXC-21, OBS-1 and the rules each phase lists.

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

- Event log is NATS JetStream (EXC-90); amounts are i128 minor units and prices rust_decimal (EXC-91); commits keep `<area>: <what>` (EXC-95); gates run locally, no workflow tasks (SEC-7).
- 2026-12-09 No GitHub workflow work in any plan: no task adds, edits or runs a workflow; gates run locally. CI is a later item the owner triggers (SEC-7).

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-2.1](./phase-01-secrets-gitignore-patterns-env-example-audit) | Secrets: .gitignore patterns, env example audit, gitleaks allowlist of the public test mnemonic | infra | haiku | no | OXB-1.1 |
| [OXB-2.2](./phase-02-lefthook-pre-commit-running-gitleaks-on) | lefthook pre-commit running gitleaks on staged files | infra | haiku | no | OXB-2.1 |
| [OXB-2.3](./phase-03-check-script-github-workflows-use-workflow) | Check script: GitHub workflows use workflow_dispatch only | infra | haiku | no | — |
| [OXB-2.4](./phase-04-cargo-deny-msrv-clippy-pedantic-profile) | cargo-deny, MSRV, clippy pedantic profile and missing_docs for library crates | rust | sonnet | no | OXB-1.1 |
| [OXB-2.5](./phase-05-adrs-0001-0006-and-docs-adr) | ADRs 0001-0006 and docs/adr index | docs | sonnet | no | — |
| [OXB-2.6](./phase-06-changelog-notice-third-party-and-the) | CHANGELOG, NOTICE, THIRD_PARTY and the go-public checklist | docs | haiku | no | — |
| [OXB-2.7](./phase-07-crate-oxb-infra-observability-json-tracing) | Crate oxb_infra_observability: JSON tracing, OTLP export, Prometheus /metrics | rust | sonnet | no | OXB-1.1 |
| [OXB-2.8](./phase-08-crate-oxb-kernel-money-minor-units) | Crate oxb_kernel_money: minor units, Decimal prices, rounding modes, and the TS money helpers | core | opus | no | OXB-1.1 |
| [OXB-2.9](./phase-09-crate-oxb-infra-eventlog-eventlog-trait) | Crate oxb_infra_eventlog: EventLog trait, in-process driver, NATS JetStream driver | rust | opus | no | OXB-1.1 |
| [OXB-2.10](./phase-10-cluster-runtime-redis-pub-sub-realtime) | Cluster runtime: Redis pub/sub realtime, transactional outbox relay, DEPLOY_MODE cluster | rust | opus | no | OXB-2.9 |
| [OXB-2.11](./phase-11-service-binaries-skeleton-and-single-mode) | Service binaries skeleton and single-mode supervisor | rust | opus | no | OXB-2.7, OXB-2.9 |
| [OXB-2.12](./phase-12-demo-compose-postgres-redis-nats-minio) | Demo compose: Postgres, Redis, NATS, MinIO, Mailpit, Prometheus, Grafana | infra | sonnet | no | OXB-2.11 |
| [OXB-2.13](./phase-13-test-phase-0-contract-suites-and) | Test: phase 0 contract suites and gates | test | sonnet | no | OXB-2.1, OXB-2.2, OXB-2.3, OXB-2.4, OXB-2.7, OXB-2.8, OXB-2.9, OXB-2.10, OXB-2.11, OXB-2.12, OXB-2.15, OXB-2.16 |
| [OXB-2.14](./phase-14-bump-dependencies-flagged-by-cargo-deny) | Bump dependencies flagged by cargo-deny (rsa, rustls 0.21 via aws-sdk-s3, zip, lettre, serde_json) and drop their deny.toml ignores | rust | sonnet | no | — |
| [OXB-2.15](./phase-15-fix-campaign-test-send-test-uses) | Fix: campaign test-send test uses its own admin address | test | haiku | no | — |
| [OXB-2.16](./phase-16-fix-shutdown-overruns-its-budget-under) | Fix: shutdown overruns its budget under a full workspace run | rust | haiku | no | — |
<!-- phases:end -->

## Success criteria

- [ ] <!-- observable result, rule IDs it proves -->

## Out of scope

-

## Open questions

-
