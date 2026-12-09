---
title: OXB-14.2 SEC-9 email OTP step-up for API keys and security settings (API)
id: OXB-14.2
kind: phase
plan: OXB-14
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-14-2
blocked_by: []
specs: [SEC-9, ACC-72]
created: 2026-12-09
updated: "2026-12-09"
order: 2
started: "2026-12-09"
finished: "2026-12-09"
minutes: 2
---

# OXB-14.2 SEC-9 email OTP step-up for API keys and security settings (API)

Plan: [OXB-14](./plan)

## Goal

API key creation and the security-settings operations refuse unless the member passed an email OTP step-up in the last 5 minutes.

## Spec

SEC-9, ACC-72; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P0** `apps/rust-api/crates/modules/apikeys/src/http/create_api_key.rs:49-56` takes only `MemberAuth`; no step-up exists anywhere (`grep -ri "step.?up" apps/rust-api/crates` is empty). A stolen access token mints a `TRADE` key, and signing out of every device does not revoke it (only `users.deleted` does, `apps/rust-api/crates/modules/apikeys/src/app/listeners.rs:18`).
- **P0** same gap on the security settings: `apps/rust-api/crates/modules/users/src/http/request_email_change.rs:35`, `apps/rust-api/crates/modules/users/src/http/unlink_identity.rs:33` take only `ConsentedMember`.

## Expected

SEC-9 (security.md:21): an operation (e.g. `requestStepUpOtp` / `verifyStepUp`) issues a short-lived step-up proof (claim on the session or a one-time token, 5 min); `createApiKey`, `requestEmailChange`, `unlinkIdentity` (and later withdrawals) answer 403 `STEP_UP_REQUIRED` without it. Code in `packages/core` and `oxb_kernel_core::codes`; the operations and code written into security.md / accounts.md.

## Files owned

- Create: step-up operations in `apps/rust-api/crates/modules/auth/src/{app,http}/` (`pnpm gen rust:operation auth …`), an extractor in `apps/rust-api/crates/modules/auth_port` or `apps/rust-api/crates/kernel/http/src/guard.rs`
- Modify: `apps/rust-api/crates/modules/apikeys/src/http/create_api_key.rs`, `apps/rust-api/crates/modules/users/src/http/{request_email_change,unlink_identity}.rs`, `apps/rust-api/crates/kernel/core/src/codes.rs`, `packages/core/src` (error code), `apps/specs/specs/oxbourse/security.md`, `apps/specs/specs/oxbourse/accounts.md`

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

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 2m: requestStepUpOtp/verifyStepUp (5 min proof per session, own OTP kind and cooldown), Guards::require_step_up bound by auth; createApiKey, requestEmailChange, unlinkIdentity answer 403 STEP_UP_REQUIRED without it; unit + http + flow tests
