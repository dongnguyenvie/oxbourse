---
title: "OXB-2.6 CHANGELOG, NOTICE, THIRD_PARTY and the go-public checklist"
id: OXB-2.6
kind: phase
plan: OXB-2
status: done
area: docs
model: haiku
brainstorm: no
priority: P0
owner: worker
branch: task/oxb-2-6
blocked_by: []
specs: [OSS-3, OSS-9, OSS-11]
created: 2026-12-09
updated: "2026-12-09"
order: 6
started: "2026-12-09"
finished: "2026-12-09"
minutes: 1
---

# OXB-2.6 CHANGELOG, NOTICE, THIRD_PARTY and the go-public checklist

Plan: [OXB-2](./plan)

## Goal

The files exist and check:docs passes.

## Spec

OSS-3, OSS-9, OSS-11; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `CHANGELOG.md`, `THIRD_PARTY.md`, `docs/go-public.md`
- Modify: `NOTICE` (points to `THIRD_PARTY.md` now that it exists), this ticket file

## Steps

1. Create `CHANGELOG.md` in Keep a Changelog form (OSS-9): `Unreleased` section, semver from `0.1.0`,
   entries for the user-visible files already in the repo.
2. Create `THIRD_PARTY.md` with the OSS-3 table (source URL, commit, licence, path); no copied code yet, so the table is empty.
3. Create `docs/go-public.md`, the OSS-11 checklist: gitleaks over the tree and full history, `cargo deny check licenses`, SEC-8 secret scanning, internal hostnames removed, SECURITY contact set, plus the release tag step (OSS-9).
4. Update the `NOTICE` pointer to `THIRD_PARTY.md`.
5. Format the new markdown with prettier, then run the gates.

## Acceptance

- [x] `CHANGELOG.md`, `THIRD_PARTY.md` and `docs/go-public.md` exist and follow the OSS-3, OSS-9 and OSS-11 rules.
- [x] `NOTICE` no longer says THIRD_PARTY.md is only "once any is added".
- [x] `pnpm gates:docs` passes.

## Gates

- [x] `pnpm gates:docs` (`check:docs` and `lint:spec`) passes; no tests, build or dev server run.

## Notes

- No spec rule was added: OSS-3, OSS-9 and OSS-11 already describe the three files, and `CONTRIBUTING.md` already points to `THIRD_PARTY.md`.
- `docs/codebase-summary.md` (the "where to find what" index) does not list `docs/go-public.md` yet; it is outside this ticket's Files owned, so a later docs change should add it.
- `cargo deny check licenses` (the OSS-11 licence audit) runs from `apps/rust-api` once OXB-2.4 adds `deny.toml`; the checklist names it but it is not run here.

## Log

- 2026-12-09 todo → in-progress (worker)
- 2026-12-09 in-progress → done (worker) in 1m: Shipped CHANGELOG.md (Keep a Changelog, Unreleased), THIRD_PARTY.md (OSS-3 table, empty), docs/go-public.md (OSS-11 checklist), NOTICE pointer; gates:docs and prettier pass; plan/oxb-2 merged.
