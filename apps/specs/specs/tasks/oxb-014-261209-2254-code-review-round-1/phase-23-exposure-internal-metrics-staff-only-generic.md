---
title: "OXB-14.23 Exposure: internal /metrics, staff-only generic upload"
id: OXB-14.23
kind: phase
plan: OXB-14
status: done
area: rust
model: haiku
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-14-23
blocked_by: []
specs: [ENG-70, OBS-1]
created: 2026-12-09
updated: "2026-12-10"
order: 23
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-14.23 Exposure: internal /metrics, staff-only generic upload

Plan: [OXB-14](./plan)

## Goal

`/metrics` is not served on the public API port and `createPresignedUpload` accepts only staff.

## Spec

ENG-70, OBS-1; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P2** `apps/rust-api/crates/modules/files/src/http/create_presigned_upload.rs:86` takes `MemberAuth`; ENG-70 says the generic upload accepts only an admin principal. Members can mint public objects (free image hosting within the quota). No web code calls it as a member.
- **P3** `apps/rust-api/crates/app/src/run.rs:155` `app.merge(metrics.router())` and `apps/rust-api/crates/infra/observability/src/metrics.rs:133` serve `/metrics` unauthenticated on the API port (book depth, posting rate, reconciliation drift).

## Expected

`AdminAuth` on the generic upload; metrics on a separate internal listener (config port) or behind a token.

## Files owned

- Modify: `apps/rust-api/crates/modules/files/src/http/create_presigned_upload.rs`, `apps/rust-api/crates/app/src/run.rs`, `apps/rust-api/crates/infra/observability/src/metrics.rs`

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

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: Generic presign is staff-only (AdminAuth, ENG-70); /metrics leaves the public port for an internal METRICS_PORT listener (ENG-40). Gates and the changed integration tests pass.
