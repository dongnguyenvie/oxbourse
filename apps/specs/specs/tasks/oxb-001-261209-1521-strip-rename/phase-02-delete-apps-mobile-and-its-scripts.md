---
title: "OXB-1.2 Delete apps/mobile and its scripts, gates and config"
id: OXB-1.2
kind: phase
plan: OXB-1
status: done
area: infra
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: dongnguyenvie/oxb-1-2
blocked_by: []
specs: [EXC-4]
created: 2026-12-09
updated: "2026-12-09"
order: 2
started: "2026-12-09"
finished: "2026-12-09"
minutes: 16
---

# OXB-1.2 Delete apps/mobile and its scripts, gates and config

Plan: [OXB-1](./plan)

## Goal

`apps/mobile` is gone with every script, gate, generator target and config line that named it (§3.9 An app not built).

## Spec

EXC-4; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Delete: `apps/mobile`, `scripts/gen/targets/mobile.mjs`, `docs/mobile-architecture.md`.
- Modify: root `package.json`, `pnpm-lock.yaml`, `pnpm-workspace.yaml`, `.gitignore`, `.prettierignore`, `.ls-lint.yml`, `scripts/setup.mjs`, `scripts/strip-terms.mjs`, `scripts/gen/{index,check}.mjs`, `scripts/gen/targets/core.mjs`, `scripts/gen/lib/openapi-op.mjs`, `packages/repo-skills/tasks.config.json`, `CLAUDE.md`, `AGENTS.md`, `README.md`, `docs/{codebase-summary,design-guidelines,workflow}.md`, `packages/core` comments and README, two comments in `apps/rust-api`.

## Steps

1. `git rm -r apps/mobile`, the mobile generator target and `docs/mobile-architecture.md`; `pnpm install` rewrites the lockfile.
2. Root scripts, generator targets and gen:check rows, `setup.mjs`, ignore and lint configs, `strip-terms.mjs`, the task areas and gates; fix the react-overrides comment.
3. Docs and comments that named the app (not the spec, `docs/new-project.md`, `web.md`: see Notes).

## Acceptance

- [x] `apps/mobile` is gone; no script, gate, generator target or config names it outside the spec and `docs/new-project.md`.

## Gates

- [x] `pnpm gates:infra`

## Notes

- Left for OXB-1.7 (spec and docs): mobile mentions in `apps/specs/specs/oxbourse/*`, `SUMMARY.md`, `docs/new-project.md`, `docs/code-standards.md`, `mockups/`; for OXB-1.6: web comments naming the mobile app (`layouts/app.vue`, `pages/app/index.vue`).
- `pnpm gen:check` builds the whole Rust workspace in a temp copy (about 5 GB); the disk was full once, build output of an old project was deleted.
- The lockfile also moved some peer-variant hashes after the install.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 16m: apps/mobile, its generator target, scripts, gates, config and docs removed; gates:infra passes
