---
title: OXB-14.13 Web session server routes call the generated auth services
id: OXB-14.13
kind: phase
plan: OXB-14
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-14-13
blocked_by: []
specs: [ENG-66, ENG-131]
created: 2026-12-09
updated: "2026-12-09"
order: 13
started: "2026-12-09"
finished: "2026-12-09"
minutes: 4
---

# OXB-14.13 Web session server routes call the generated auth services

Plan: [OXB-14](./plan)

## Goal

The Nuxt session and admin-session server routes call the Orval services, and `pnpm check:api:web` catches a hand-written URL there.

## Spec

ENG-66, ENG-131; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P1** `apps/web/server/api/session/sign-in.post.ts:9-12` maps methods to hand-written paths (`'/v1/auth/email-otp/verify'`), as do `refresh.post.ts:32` and `apps/web/server/api/admin-session/*`; `apps/web/app/core/session/server/session-api.ts:23` re-declares `ApiAuthPayload` and `:65` calls `fetch(`${restUrl}${path}`)`. ENG-66 names these routes. The gate misses it: `scripts/check-web-api.mjs` walks only `apps/web/app` and exempts `app/core/session/` (`:54`).

## Expected

Server routes use the generated `auth` / `admin-auth` functions with a server-side mutator; the gate walks `apps/web/server` and drops the exemption.

## Files owned

- Modify: `apps/web/server/api/session/**`, `apps/web/server/api/admin-session/**`, `apps/web/app/core/session/server/session-api.ts`, `scripts/check-web-api.mjs`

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
- 2026-12-09 in-progress → done (Dong Nguyen) in 4m: Session routes call generated server output (auth, users, admin-auth) via serverFetch; gate walks apps/web/server, exemption dropped; ENG-431 (4) updated
