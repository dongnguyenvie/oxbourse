---
title: "OXB-15.22 Web shell consistency: i18n routes, home links, binary store and live totals, dependencies"
id: OXB-15.22
kind: phase
plan: OXB-15
status: done
area: web
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-15-22
blocked_by: [OXB-15.21]
specs: [ENG-385, ENG-410, ENG-140, ENG-534, XUI-8]
created: 2026-12-10
updated: "2026-12-10"
order: 22
started: "2026-12-10"
finished: "2026-12-10"
minutes: 15
---

# OXB-15.22 Web shell consistency: i18n routes, home links, binary store and live totals, dependencies

Plan: [OXB-15](./plan)

## Goal

The app shell routes, home page, binary state and web dependencies follow the web rules.

## Spec

ENG-385, ENG-410, ENG-140, ENG-534, XUI-8; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P2** `app/copy/me`, `app/copy/lead`, `admin/binary`, `admin/assets` are not set to `false` in `i18n.pages` of `apps/web/nuxt.config.ts`: stray `/vi/...` routes exist (ENG-385).
- **P2** `apps/web/app/views/app/home/view.vue` is still "a placeholder until the exchange screens arrive"; web.md Acceptance 1 wants it to link to the demo screens (the first screen after sign-up in the demo).
- **P2** `useState` in `apps/web/app/features/binary/composables/use-binary-account.ts:23` (a Pinia store is expected, ENG-410); a `gap` on `binary.round.*` is never handled and the Up/Down stake totals are published only on status changes (XUI-8); binary orders' `failure`/`loading` are never shown; binary statuses live in the feature, not `packages/core`.
- **P3** `apps/web/package.json` uses caret ranges (`"^5.3.0"` …), against CLAUDE.md rule 10 / ENG-534; `text-white` in futures and a hex fallback in `apps/web/app/features/*/components/candle-chart.vue:93` (ENG-140); lowercase input silently disables Submit in the admin market symbol and network contract-address fields.

## Expected

The four routes in `i18n.pages`; the home page links spot, futures, binary, copy, wallet and faucet; binary state in a Pinia store with gap resync and live totals (API publishes totals on each order or the web polls, spec decides); exact versions; tokens only; inputs normalised.

## Files owned

- Modify: `apps/web/nuxt.config.ts`, `apps/web/app/views/app/home/**`, `apps/web/app/features/binary/**`, `apps/web/app/stores/` (binary store), `apps/web/package.json` + `pnpm-lock.yaml` (owner of the lockfile in this wave), `apps/web/app/features/*/components/candle-chart.vue`, `packages/core/src/` (binary enums), `apps/web/i18n/locales/{en,vi}.json` (home, binary keys)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [x] Finding 1 no longer holds (re-check its file:line).
- [x] Finding 2 no longer holds (re-check its file:line).
- [x] Finding 3 no longer holds (re-check its file:line).
- [x] Finding 4 no longer holds (re-check its file:line).

## Gates

- [x] `pnpm --filter web check-types`
- [x] `pnpm check:api:web`
- [x] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 15m: four routes unprefixed; home links the demo screens (XUI-27); binary store, gap resync, live totals published on each stake (BIN-25, XUI-26), orders loading/failure, statuses in core; exact web versions, token colours, normalised admin inputs (XUI-28), admin side label. gates:rust, gates:web, check:api:web, lint:spec ok; oxb_app DB suites 148 passed, 1 ignored; unit 49; web tests 37.
