---
title: OXB-15.46 Oxbourse logo and favicon
id: OXB-15.46
kind: phase
plan: OXB-15
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-46
blocked_by: []
specs: [WSH-50, WSH-51, WSH-52, WEB-12b, ENG-140]
created: 2026-12-10
updated: "2026-12-10"
order: 46
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-15.46 Oxbourse logo and favicon

Plan: [OXB-15](./plan)

## Goal

The web app and the mails carry an original Oxbourse mark in place of the inherited boilerplate
icons.

## Spec

web-shell *Brand* (WSH-50..52), WEB-12b (og:image), ENG-140 (tokens).

## Files owned

- Create: `mockups/oxbourse/logo-oxb-15-46/`, `apps/web/public/{favicon.ico,apple-touch-icon.png,icon-192.png,icon-512.png,icon-maskable-512.png,site.webmanifest}`, `packages/email/src/components/brand-masthead.tsx`
- Modify: `apps/web/public/{favicon.svg,og-image.png}`, `apps/web/app/shared/components/{brand-mark,app-logo}.vue`, `apps/web/app/views/admin/sign-in/view.vue`, `apps/web/app/assets/css/main.css`, `apps/web/nuxt.config.ts`, `packages/email/src/{theme.ts,components/layout.tsx}`, `web-shell.md`, `docs/design-guidelines.md`

## Steps

1. Three options, compared on one page; A (Rising ox) applied.
2. Logo tokens, mark component, icons, manifest, theme-color, og:image, mail masthead.

## Acceptance

- [x] No heart icon or its og:image left in the repo.
- [x] Every declared icon and manifest icon is served.
- [x] Screenshots of header, sign-in and browser tab, desktop and 390 px.

## Gates

- [x] `pnpm gates:web`, `pnpm gates:email`, `pnpm --filter web test`, `pnpm lint:spec`, `pnpm check:docs`.

## Notes

Follow-up (not in this phase): the mail copy and subjects, the admin TOTP issuer and the data
export readme still say "Boilerplate", and the mail buttons keep the old indigo palette.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: option A applied; options in mockups/oxbourse/logo-oxb-15-46
