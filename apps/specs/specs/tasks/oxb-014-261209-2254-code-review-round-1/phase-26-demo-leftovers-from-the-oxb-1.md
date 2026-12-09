---
title: OXB-14.26 Demo leftovers from the OXB-1 strip
id: OXB-14.26
kind: phase
plan: OXB-14
status: done
area: rust
model: haiku
brainstorm: no
priority: P3
owner: Dong Nguyen
branch: task/oxb-14-26
blocked_by: [OXB-14.24, OXB-14.45]
specs: [ENG-583]
created: 2026-12-09
updated: "2026-12-10"
order: 26
started: "2026-12-10"
minutes: 5
rerun: yes
finished: "2026-12-10"
---

# OXB-14.26 Demo leftovers from the OXB-1 strip

Plan: [OXB-14](./plan)

## Goal

No port, adapter or comment refers to the removed demo modules or the Go API.

## Spec

ENG-583; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P3** `apps/rust-api/crates/modules/notifications/src/app/ports.rs:127` `trait Chats` still gates push (`push_gate.rs:75`); `apps/rust-api/crates/modules/auth/src/app/ports.rs:185,191` `BanListChecker` / `SanctionAppeals`; no-op adapters in `apps/rust-api/crates/app/src/adapters/noop.rs` lack the `// TODO(<task id>)` ENG-583 requires.
- **P3** `apps/rust-api/crates/infra/security/src/lib.rs:62-63` mentions "a one-off `go verify` run" and `RB_EMIT_DIR`.

## Expected

Remove the demo ports and their no-op adapters (or tag each kept one with a task id); fix the comment.

## Files owned

- Modify: `apps/rust-api/crates/modules/notifications/src/app/{ports,push_gate}.rs`, `apps/rust-api/crates/modules/auth/src/app/ports.rs`, `apps/rust-api/crates/app/src/adapters/noop.rs`, `apps/rust-api/crates/infra/security/src/lib.rs`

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
- 2026-12-10 in-progress → done (Dong Nguyen) in 5m: Tagged the kept no-op providers with TODO(OXB-14.26) (ENG-583); removed the go-verify emit helper and its writes from infra/security tests. Chats port kept with its tag; no ticket ports the chat or ban-list providers yet.
- 2026-12-10 done → blocked (Dong Nguyen): waiting for OXB-14.45
- 2026-12-10 blocked → done (Dong Nguyen): leftovers finished by OXB-14.45
