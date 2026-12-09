---
title: "OXB-1.7 Spec and docs: withdraw removed rules, rewrite principles and module map, strip-terms"
id: OXB-1.7
kind: phase
plan: OXB-1
status: done
area: spec
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-1-7
blocked_by: [OXB-1.3]
specs: [ENG-561, ENG-536]
created: 2026-12-09
updated: "2026-12-09"
order: 7
started: "2026-12-09"
finished: "2026-12-09"
minutes: 1
---

# OXB-1.7 Spec and docs: withdraw removed rules, rewrite principles and module map, strip-terms

Plan: [OXB-1](./plan)

## Goal

The spec withdraws the rules of removed modules and mobile, `_index.md` principles describe the exchange, docs name only existing commands; lint:spec and check:docs pass.

## Spec

ENG-561, ENG-536; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Modify: `apps/specs/specs/oxbourse/*.md` (chat, photos, safety, moderation, subscriptions as stub files; accounts, admin, app-settings, engineering, exchange, notifications, web, web-shell, `_index`), `SUMMARY.md`, `README.md`, `CLAUDE.md` (product line of the web row), `docs/{codebase-summary,web-architecture,workflow}.md`, `scripts/strip-terms.mjs`.

## Steps

1. Rewrite the five demo spec files as permanent withdrawn stubs; withdraw the removed sections of web, accounts (Facebook, phone, Apple, mobile screens, member directory), notifications and engineering (mobile).
2. Rewrite `_index.md` principles (P8..P12 for the exchange), glossary, constants and API module map; SUMMARY principles.
3. Update docs examples and `scripts/strip-terms.mjs` (terms, ALLOW).

## Acceptance

- [x] `pnpm lint:spec` 0 duplicates, no reused stub; `pnpm check:docs` passes.
- [x] `pnpm check:strip` reports 0 hits under `apps/specs/specs`, `docs`, `SUMMARY.md`, `README.md`, `CLAUDE.md` (ALLOW entries carry reasons).

## Gates

- [x] `pnpm gates:spec`

## Notes

- Left to other phases: the admin metrics code (`modules/admin/src/app/metrics.rs`, `kernel/core/src/enums.rs`, `packages/core/src/enums/admin.enum.ts`) still has `FIRST_MESSAGES`, `MESSAGES`, `REPORTS`, `BANS`, `ACTIVE_SUBSCRIPTIONS`, `REVENUE`, which the spec no longer lists (ADM-44 withdrawn). `packages/core` still exports chat, photo, safety and subscription constants.
- `engineering.md` keeps the demo modules as examples in convention rules (one ALLOW entry); reword them when a rule is next edited.
- `SUMMARY.md` principles are renumbered 1..6; the spec numbers are P8..P12.
- `CLAUDE.md` still lists `apps/mobile` (OXB-1.2 owns it).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 1m: Demo spec files stubbed, mobile/Apple/Facebook/phone rules withdrawn, principles P8..P12 and module map rewritten, docs and strip-terms updated; check:strip clean on spec and docs
