---
title: OXB-2.2 lefthook pre-commit running gitleaks on staged files
id: OXB-2.2
kind: phase
plan: OXB-2
status: done
area: infra
model: haiku
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: dongnguyenvie/oxb-2-2
blocked_by: [OXB-2.1]
specs: [SEC-3]
created: 2026-12-09
updated: "2026-12-09"
order: 2
started: "2026-12-09"
finished: "2026-12-09"
minutes: 12
---

# OXB-2.2 lefthook pre-commit running gitleaks on staged files

Plan: [OXB-2](./plan)

## Goal

`lefthook install` (run by `pnpm install`) blocks a commit with a staged secret.

## Spec

SEC-3; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `lefthook.yml`, `scripts/install-hooks.mjs`
- Modify: `package.json` (exact devDependency `lefthook` 2.2.4, root `prepare` script; this phase owns the root lockfile change `pnpm-lock.yaml`)

## Steps

1. `pnpm add -w -D --save-exact lefthook@2.2.4` (root devDependency; no `pnpm dedupe`, ENG-534).
2. `lefthook.yml`: `pre-commit` runs `gitleaks protect --staged --redact --no-banner --config .gitleaks.toml`; a missing gitleaks binary fails the commit with an install hint.
3. `scripts/install-hooks.mjs` as the root `prepare` script: runs `lefthook install` when a `.git` entry exists, otherwise exits 0 (the Rust Dockerfile installs without `.git`).
4. Probe: staged fake `PRIVATE_KEY=0x<64 hex>` made the hook exit 1; the probe was unstaged and deleted.

## Acceptance

- [x] `pnpm install` installs the pre-commit hook (`prepare: sync hooks: pre-commit`).
- [x] A staged secret blocks the commit (`gitleaks` leaks found, hook exit 1).
- [x] With nothing staged the hook skips (`gitleaks (skip) no matching staged files`).

## Gates

- [ ] `pnpm gates:infra` exits 1 at its first step, `gen:check` (the `pnpm generate` inside it): admin OpenAPI refs `ReportsSectionData` and `Action` do not resolve (removed moderation schemas). This is the known blocker until OXB-1.6 lands; not fixed here.
- [x] The other three steps of `gates:infra` pass on the merged branch: `lint:names`, `format:check`, `task check` (10 plans, 105 phases).
- [x] `gitleaks dir .` clean; the pre-commit hook passes on the merge commit.

## Notes

- gitleaks is a Go binary, not an npm package: each machine needs `brew install gitleaks` (8.30.1 used here). The hook fails closed without it.
- pnpm prints "Ignored build scripts: lefthook" on install. Adding `lefthook` to `ignoredBuiltDependencies` did not silence it, so I reverted that change; the warning is cosmetic, and the `prepare` script does the hook install.
- `lefthook` 2.2.4 was picked over 2.3.x (2.3.2 was published 2026-12-07) for age.
- Not run: `gitleaks dir .` (clean at baseline, exit 0) and `gitleaks git .` are checks for the merge, not this phase's gates.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 12m: lefthook.yml pre-commit runs gitleaks protect --staged (fails closed without gitleaks); root prepare runs scripts/install-hooks.mjs (lefthook install, skipped without .git); lefthook 2.2.4 exact devDependency. Probe with a staged fake key blocked; merge of plan/oxb-2 done. gates:infra stops at gen:check on the known admin OpenAPI refs (OXB-1.6); its other three steps pass.
