---
title: "OXB-14.24 Observability: request and job spans, typed library errors, log field names"
id: OXB-14.24
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-14-24
blocked_by: [OXB-14.9, OXB-14.16, OXB-14.23]
specs: [OBS-1, ENG-585]
created: 2026-12-09
updated: "2026-12-10"
order: 24
started: "2026-12-10"
finished: "2026-12-10"
minutes: 17
---

# OXB-14.24 Observability: request and job spans, typed library errors, log field names

Plan: [OXB-14](./plan)

## Goal

Every request and job runs in a span with `request_id` / `member_id`, library crates return typed errors, and log fields use one name each.

## Spec

OBS-1, ENG-585; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P2** `request_span` (`apps/rust-api/crates/infra/observability/src/logging.rs:104`) has no caller; HTTP logs one access line (`apps/rust-api/crates/kernel/http/src/middleware.rs:47`) and queue `dispatch` (`apps/rust-api/crates/infra/queue/src/backend.rs:79`) opens no span (OBS-1).
- **P2** library functions return `String` errors (ENG-585): `apps/rust-api/crates/infra/observability/src/logging.rs:69,75`, `sentry_setup.rs:40`, `apps/rust-api/crates/infra/security/src/keys.rs:26`, `apps/rust-api/crates/kernel/http/src/openapi.rs:149`, `apps/rust-api/crates/kernel/http/src/health.rs:50`, `apps/rust-api/crates/infra/queue/src/registry.rs:198`.
- **P3** `err =` at ~19 sites (`apps/rust-api/crates/app/src/single.rs:77`, `service.rs:135`, `apps/rust-api/crates/kernel/http/src/context.rs:84`) vs `error =` at ~68; `user_id` at 6 sites (`apps/rust-api/crates/modules/auth/src/app/sign_in.rs:145`, `apps/rust-api/crates/modules/users/src/app/purge_account.rs:85`) where OBS-1 says `member_id`.

## Expected

Span layer in the HTTP middleware and queue dispatch; `thiserror` enums; `error` and `member_id` field names.

## Files owned

- Modify: `apps/rust-api/crates/infra/observability/src/**`, `apps/rust-api/crates/kernel/http/src/{middleware,openapi,health,context}.rs`, `apps/rust-api/crates/infra/queue/src/{backend,registry}.rs`, `apps/rust-api/crates/infra/security/src/keys.rs`, the log call sites named above

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [x] Finding 1 no longer holds (re-check its file:line).
- [x] Finding 2 no longer holds (re-check its file:line).
- [x] Finding 3 no longer holds (re-check its file:line).

## Gates

- [x] `pnpm gates:rust`
- [x] `pnpm format:check`
## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 17m: request/job spans in oxb_kernel_core::span (OBS-1 extended); thiserror enums for the String errors; error/member_id log fields. cargo test --workspace: 24 failures that predate this ticket (copytrading fixture inserts the dropped futures_markets.max_leverage column; 3 upload tests in files_support_notifications_flows answer 401, reproduced on the base).
