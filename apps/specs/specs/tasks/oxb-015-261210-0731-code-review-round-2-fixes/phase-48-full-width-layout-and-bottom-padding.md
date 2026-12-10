---
title: OXB-15.48 Full-width layout and bottom padding
id: OXB-15.48
kind: phase
plan: OXB-15
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-48
blocked_by: []
specs: [WSH-32, WSH-34, WSH-35, ENG-146]
created: 2026-12-10
updated: "2026-12-10"
order: 48
started: "2026-12-10"
finished: "2026-12-10"
minutes: 5
---

# OXB-15.48 Full-width layout and bottom padding

Plan: [OXB-15](./plan)

## Goal

Every page fills the same full-width container, nothing sits under the phone tab bar, and loading
areas show skeletons.

## Spec

WSH-32 (tab bar only below `md`, bottom room with the safe-area inset), WSH-34 (one page container),
WSH-35 (no page transition, skeletons), ENG-146.

## Files owned

- Create: `mockups/oxbourse/screenshots-oxb-15-48/`.
- Modify: the web layouts, shell, `main.css` (`page-container`), `nuxt.config.ts` (viewport, no page
  transition), page and view wrappers, loading states, EN / VI locales, `web-shell.md`.

## Steps

1. `page-container` utility in the app, admin and public layouts; pages drop their own widths.
2. The tab bar has one root so `md:hidden` applies; `viewport-fit=cover`; the futures sticky bar
   sits above the tab bar.
3. More columns on wide screens: wallet, copy trading.
4. `SharedSpinner pane` draws skeleton rows; panels that showed empty tables while loading show them.

## Acceptance

- [x] Member content width is the same on every page: 390 / 528 / 1040 / 1600 px at 390 / 768 /
      1280 / 1920, also when clicking through every tab and More item.
- [x] No sideways scroll at 390, 768, 1280, 1920, dark and light.
- [x] No tab bar from `md` up.
- [x] Before / after screenshots in `mockups/oxbourse/screenshots-oxb-15-48/`.

## Gates

- [x] `pnpm gates:web`, `pnpm check:api:web`, `pnpm --filter web test`, `pnpm lint:spec`.

## Notes

No new test for the shared container: the coordinator's later instruction skips new tests for
low-impact layout work. Checked in a local browser; the iOS safe-area inset was not seen on a device.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 5m: full-width page container, bottom padding, no tab bar on desktop, loading skeletons
