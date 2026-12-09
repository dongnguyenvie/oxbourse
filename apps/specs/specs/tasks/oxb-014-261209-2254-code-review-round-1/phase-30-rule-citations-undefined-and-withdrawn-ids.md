---
title: "OXB-14.30 Rule citations: undefined and withdrawn ids"
id: OXB-14.30
kind: phase
plan: OXB-14
status: todo
area: docs
model: haiku
brainstorm: no
priority: P2
owner:
branch:
blocked_by: [OXB-14.1, OXB-14.2, OXB-14.4, OXB-14.5, OXB-14.6, OXB-14.7, OXB-14.8, OXB-14.9, OXB-14.10, OXB-14.14, OXB-14.15, OXB-14.16, OXB-14.17, OXB-14.18, OXB-14.20, OXB-14.21, OXB-14.22, OXB-14.24, OXB-14.25, OXB-14.26, OXB-14.29, OXB-14.40, OXB-14.41, OXB-14.42, OXB-14.43]
specs: [ENG-536, ENG-531]
created: 2026-12-09
updated: "2026-12-10"
order: 30
---

# OXB-14.30 Rule citations: undefined and withdrawn ids

Plan: [OXB-14](./plan)

## Goal

Every rule id cited in code, docs and spec is defined and live.

## Spec

ENG-536, ENG-531; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P3** undefined: `ACC-12` at 6 sites (`apps/rust-api/crates/modules/auth/src/app/otp_mail_job.rs:13,89`, `domain/jobs.rs:6`, `app/request_email_otp.rs:24`, `app/testing.rs:643`, `apps/rust-api/crates/app/tests/users_auth_flows.rs:316`; accounts.md jumps from ACC-11a to ACC-13, likely ACC-11a); `ACC-89` and a non-existent `admin-console.md` at `apps/rust-api/crates/modules/admin/src/lib.rs:2`.
- **P2** withdrawn ids cited as live: ENG-111..113 at `CLAUDE.md:45`; ENG-575 (→ ENG-599) ×25 (e.g. `apps/rust-api/crates/infra/events/src/lib.rs:88`); ENG-483..488 (→ ENG-588) ×~55 (e.g. `apps/rust-api/crates/modules/ledger/src/domain/jobs.rs:1`); ENG-91, ENG-102, ENG-474 in `apps/rust-api/crates/infra/events/src/lib.rs`; ACC-191 at `apps/rust-api/migrations/20261209160000_baseline.sql:499` (applied: leave the file, note it); ADM-44, NTF-3; ~15 in `docs/code-standards.md:8-22`; inside the spec ENG-599 (`engineering.md:565`) cites ENG-575 and ENG-240 cites CHA-6.

## Expected

A script (kept as a check, e.g. in `pnpm lint:spec`) lists cited ids that are undefined or withdrawn; all hits fixed except applied migrations.

## Files owned

- Modify: comments across `apps/rust-api/crates/**`, `docs/code-standards.md`, `CLAUDE.md`, `apps/specs/specs/oxbourse/engineering.md`, `apps/specs` lint script

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:docs` and the gate of each app touched
- [ ] `pnpm format:check`
## Notes

## Log
