---
title: "OXB-14.3 Web: step-up OTP dialog for email change and identity unlink"
id: OXB-14.3
kind: phase
plan: OXB-14
status: done
area: web
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-14-2
blocked_by: [OXB-14.2, OXB-14.11]
specs: [SEC-9]
created: 2026-12-09
updated: "2026-12-09"
order: 3
started: "2026-12-09"
finished: "2026-12-09"
minutes: 2
---

# OXB-14.3 Web: step-up OTP dialog for email change and identity unlink

Plan: [OXB-14](./plan)

## Goal

The settings screens ask for the step-up OTP when the API answers `STEP_UP_REQUIRED` and retry the call after it.

## Spec

SEC-9; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- Follows OXB-14.2: without it, email change and unlink fail for every member once the API enforces SEC-9.

## Expected

A shared step-up dialog (feature `auth`), used by `use-email-change.ts` and the identity unlink; EN and VI keys.

## Files owned

- Create: `apps/web/app/features/auth/components/step-up-dialog.vue`, `apps/web/app/features/auth/composables/use-step-up.ts` (`pnpm gen`)
- Modify: `apps/web/app/features/settings/composables/use-email-change.ts`, the settings identity component, `apps/web/i18n/locales/{en,vi}.json`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:web`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 2m: AuthStepUpDialog + useStepUp().withStepUp retry, wired into email change and identity unlink on the settings page; EN/VI keys
