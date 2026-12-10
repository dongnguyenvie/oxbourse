---
title: "OXB-15.45 Email + password sign-in for demo"
id: OXB-15.45
kind: phase
plan: OXB-15
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner:
branch:
blocked_by: []
specs: [ACC-196, ACC-197, ACC-198, ACC-199, ACC-200, ACC-201, ACC-202, ACC-203, ACC-204, ACC-205, SEC-9, WEB-75, WEB-76]
created: 2026-12-10
updated: "2026-12-10"
order: 45
finished: "2026-12-10"
---

# OXB-15.45 Email + password sign-in for demo

Plan: [OXB-15](./plan)

## Goal

Owner decision 2026-12-10: the open-source demo must not need email delivery. Members sign up and
sign in with an email and a password (no verification); the emailed-code flow stays behind
`AUTH_EMAIL_CODE_ENABLED` (default off), and with codes off a password re-entry is the SEC-9 step-up.

## Spec

ACC-196..ACC-205 (accounts.md, *Email + password*), SEC-9 (security.md), ACC-47, ACC-90, WEB-75,
WEB-76 (web.md).

## Files owned

- Create: `apps/rust-api/migrations/20261210211501_auth_member_passwords.sql`, auth use cases and
  operations `authMethods`, `signUpWithPassword`, `signInWithPassword`, `myPassword`,
  `setPassword`, `changePassword`, `verifyStepUpPassword` (+ `app/password.rs`), web
  `features/auth/components/password-step.vue`, `features/auth/composables/use-auth-methods.ts`,
  `features/auth/password-rules.ts`, `features/settings/components/password-dialog.vue`,
  `features/settings/composables/use-password-settings.ts`, `apps/web/tests/sign-in-password.test.mjs`.
- Modify: kernel config (`AUTH_PASSWORD_ENABLED`, `AUTH_EMAIL_CODE_ENABLED`, production refusals),
  `.env.example`, auth module (sign-in, store, harness, code-flow switches), auth port
  (`auth.passwordChanged`), users registry, kernel codes and `packages/core` (codes, limits,
  analytics methods), app test configs, web sign-in view, step-up dialog, settings, EN/VI.

## Acceptance

- [x] Both flags, defaults true/false, boot refuses both off naming `AUTH_PASSWORD_ENABLED`.
- [x] Sign-up/sign-in with Argon2id, generic `INVALID_CREDENTIALS`, rate limits, audit event.
- [x] Set/change password in Settings; password step-up with codes off; code flows refused off.
- [x] Web sign-in with password + sign-up tab; code flow only when on; EN/VI.
- [x] Spec rules, OpenAPI, regenerated client; tests (unit, DB, HTTP contract, web).

## Gates

- [x] `pnpm gates:rust`, `pnpm gates:web`, `pnpm check:api:web`, `pnpm lint:spec`,
  `pnpm --filter web test`, DB suites of `oxb_mod_auth`, `oxb_app` users/auth.

## Notes

Demo deploy env: `AUTH_PASSWORD_ENABLED=true`, `AUTH_EMAIL_CODE_ENABLED=false` (both the
defaults); `AUTH_OTP_SECRET` and `SMTP_HOST` are then not required in production. No password reset
with codes off (ACC-205).

## Log

- 2026-12-10 todo → done: password sign-in, codes switch, settings, step-up by password
