---
title: "OXB-1.6 Contract and web: regenerate openapi and Orval, strip demo features and pages"
id: OXB-1.6
kind: phase
plan: OXB-1
status: done
area: web
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-1-6
blocked_by: [OXB-1.5, OXB-1.2]
specs: [EXC-4]
created: 2026-12-09
updated: "2026-12-09"
order: 6
started: "2026-12-09"
finished: "2026-12-09"
minutes: 7
---

# OXB-1.6 Contract and web: regenerate openapi and Orval, strip demo features and pages

Plan: [OXB-1](./plan)

## Goal

openapi.yaml and the web Orval output have no removed tags; the web app has no demo features, a placeholder home, and its gates pass (§3.8, §3.9).

## Spec

EXC-4; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/web/app/features/support/put-with-progress.ts` (moved from the removed photos feature)
- Modify: `apps/web/**` (orval config, features, pages, views, shell, nav, i18n, nuxt config, sign-in route), `apps/rust-api/crates/modules/admin/src/http/user_sections.rs` (coordinator note)

## Steps

1. Regenerate `openapi.yaml`, trim `orval.config.ts` tags, delete the demo features, pages and views, trim nav, routes, i18n and phone / Apple / Facebook sign-in code.

## Acceptance

- [x] openapi.yaml and the Orval outputs have no removed tags; the web app has a placeholder home.

## Gates

- [x] `pnpm gates:web`

## Notes

- Admin OpenAPI unresolved refs fixed by removing the photos, sanctions, reports, banList, chat and subscription sections from `UserSections` (`user_sections.rs`).
- `pnpm check:strip apps/web` still reports 62 hits (mostly generic words like report / appeal in comments, plus demo-notice); left for OXB-1.8.
- `packages/core` still has the moderation, photo and phone enums; not in this phase's files.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 7m: openapi regenerated, web demo features stripped, placeholder home, phone/Apple/Facebook sign-in removed, gates:web pass
