---
title: OXB-13 Release demo video
id: OXB-13
kind: plan
priority: P2
owner:
specs: []
mode: coordinated
planBranch: plan/oxb-13
created: 2026-12-09
order: 13
updated: "2026-12-09"
---

# OXB-13 Release demo video

## Overview

A short subtitled demo video (and GIF) of the finished product in the README, built by a re-runnable script, once every plan is done and green.

## Spec

No product rules; ENG-532 and ENG-536 for the scripts and docs.

## Design

Playwright tour (as the web smoke test) to EN screenshots, ffmpeg to MP4 with EN and VI SRT tracks and a GIF, all in `docs/media`, driven by `pnpm demo:video`.

## Sizing

One docs phase (scripts plus media), after every other plan's last phase.

## Decisions

- Runs last: blocked by OXB-5.10, OXB-6.11, OXB-7.14, OXB-8.12, OXB-9.11, OXB-10.6, OXB-11.2, OXB-12.7 (OXB-11.2 to be added to `blocked_by` once plan 11 is on the integration branch).

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-13.1](./phase-01-screenshots-to-a-subtitled-demo-video) | Screenshots to a subtitled demo video in the README | docs | sonnet | no | OXB-5.10, OXB-6.11, OXB-7.14, OXB-8.12, OXB-9.11, OXB-10.6, OXB-15.32 |
<!-- phases:end -->

## Success criteria

- [ ] README Demo section shows the GIF and links the MP4 (under 10 MB) and both SRT files.

## Out of scope

- Voice-over, music, hosting the video outside the repo.

## Open questions

- Store the MP4 in git (under 10 MB) or as a release asset later?
