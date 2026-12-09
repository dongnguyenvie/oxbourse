---
title: "OXB-14.9 Config: MM_*, LOG_FORMAT and OTEL read through the typed Config"
id: OXB-14.9
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner:
branch:
blocked_by: []
specs: [ENG-591]
created: 2026-12-09
updated: "2026-12-09"
order: 9
finished: "2026-12-09"
---

# OXB-14.9 Config: MM_*, LOG_FORMAT and OTEL read through the typed Config

Plan: [OXB-14](./plan)

## Goal

No code outside `kernel/config` reads the process environment, so settings in `.env` reach every component.

## Spec

ENG-591; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P1** `Vars::from_process` reads `.env` but never writes the environment (`apps/rust-api/crates/kernel/config/src/vars.rs:16-31`). These read `std::env` directly, so a value set only in `.env` is ignored: `apps/rust-api/crates/app/src/mm_bot/config.rs:116` (`MM_ENABLED=true` in `.env` leaves the bot off), `apps/rust-api/crates/infra/observability/src/logging.rs:21` (`LOG_FORMAT`, missing from `.env.example`), `apps/rust-api/crates/infra/observability/src/otel.rs:22` (`OTEL_EXPORTER_OTLP_ENDPOINT`, already parsed into `otlp_endpoint` at `apps/rust-api/crates/kernel/config/src/groups.rs:500` and unused).
- **P2** `apps/rust-api/crates/app/src/adapters/spot_admin.rs:84` builds `MmConfig::from_env("development").ok()`: a hard-coded env and a dropped error.

## Expected

An `mm_bot` group and `log_format` in `Config`, passed through `Deps` / `LogOptions`; `otel` uses `otlp_endpoint`; `.env.example` lists `LOG_FORMAT`.

## Files owned

- Modify: `apps/rust-api/crates/kernel/config/src/{groups,lib}.rs`, `apps/rust-api/crates/app/src/mm_bot/config.rs`, `apps/rust-api/crates/app/src/adapters/spot_admin.rs`, `apps/rust-api/crates/infra/observability/src/{logging,otel}.rs`, `apps/rust-api/.env.example`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-09 todo → done: MM_*, LOG_FORMAT and OTLP endpoint now read through the typed Config
