---
title: OXB-13.1 Screenshots to a subtitled demo video in the README
id: OXB-13.1
kind: phase
plan: OXB-13
status: done
area: docs
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-13-1
blocked_by: [OXB-5.10, OXB-6.11, OXB-7.14, OXB-8.12, OXB-9.11, OXB-10.6, OXB-15.32]
specs: [ENG-532, ENG-536]
created: 2026-12-09
updated: "2026-12-10"
order: 1
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-13.1 Screenshots to a subtitled demo video in the README

Plan: [OXB-13](./plan)

## Goal

A re-runnable `pnpm demo:video` drives the whole product in demo mode through a scripted tour,
captures one screenshot per step in EN, and builds `docs/media/oxbourse-demo.mp4` (1280x720,
60-90 s, under 10 MB) with EN and VI SRT subtitle tracks and a short GIF preview; `README.md`
gains a Demo section.

## Spec

ENG-532 (gates), ENG-536 (docs name only commands that exist). No product rule changes.

## Precondition (do not start before)

Run only when `cargo test --workspace` and every gate are green and no ticket of any plan is open
or blocked (`pnpm task list` shows nothing open but this one). Blocked by the last phase of every
open plan: OXB-5.10, OXB-6.11, OXB-7.14, OXB-8.12, OXB-9.11, OXB-10.6, OXB-11.2 (OXB-11 has no
test phase; add it to `blocked_by` once plan 11 is on the integration branch), OXB-12.7. A fix
phase a test phase creates later also blocks this one: check `pnpm task next` before starting.

## Files owned

- Create: `scripts/demo-video/tour.mjs` (Playwright tour and screenshots, `playwright-core` as in
  `scripts/e2e-web/smoke.mjs`), `scripts/demo-video/build.mjs` (ffmpeg stitching, SRT, GIF),
  `scripts/demo-video/steps.json` (step id, route, actions, EN and VI caption, seconds),
  `docs/media/oxbourse-demo.mp4`, `docs/media/oxbourse-demo.en.srt`,
  `docs/media/oxbourse-demo.vi.srt`, `docs/media/oxbourse-demo.gif`.
- Modify: root `package.json` (`demo:video` script, owner: this phase), `README.md` (Demo
  section), `.gitignore` (the raw screenshots folder `docs/media/.frames/`).

## Steps

1. Stack in demo mode: Docker Postgres (`docker compose -f docker-compose.dev.yml up -d`), then
   `pnpm --filter rust-api db:migrate`, the API with `DEMO_FAUCET_ENABLED=true` and the market
   maker bot on (`MM_ENABLED=true`, `MM_MEMBER_ID` of the seeded system:mm member, PAP-10..12), the index on the `replay` feed
   or live feeds, `pnpm --filter web dev`. `tour.mjs` reuses the start-and-wait helpers of
   `scripts/e2e-web/smoke.mjs` (copy, do not import across scripts if it is not exported) and
   stops what it started.
2. Tour (viewport 1280x720, locale EN, one screenshot after each step settles, no member data of
   real people): sign in (email OTP from Mailpit, as the smoke test), faucet top-up, spot market
   order and the filled trade, futures with leverage and TP/SL on the position, a binary round
   from stake to settlement, copy a lead trader, wallet deposit and withdraw screens (no real
   chain transfer), admin console (sign in with TOTP as the smoke test; dashboard, withdrawals
   queue, faucet page). 15-25 steps.
3. `build.mjs`: ffmpeg concat with per-step duration from `steps.json` (3-5 s, short cross-fade),
   `-vf scale=1280:720 -c:v libx264 -crf 28 -preset slow -pix_fmt yuv420p -movflags +faststart`;
   write the EN and VI SRT from the captions and timings, mux both as `mov_text` tracks (`language=eng`,
   `vie`) and keep the `.srt` files beside it; GIF preview of the first 8-10 s at 640 px wide,
   12 fps, palette pass (`palettegen` / `paletteuse`), under 3 MB. Fail when the MP4 is 10 MB or
   more, or the length is outside 60-90 s. ffmpeg comes from PATH; the script says so when it is
   missing (no npm ffmpeg binary dependency).
4. Captions: EN and VI written in `steps.json` (product names in EN, no source exchange names).
5. `package.json`: `"demo:video": "node scripts/demo-video/tour.mjs && node scripts/demo-video/build.mjs"`.
6. `README.md` Demo section: the GIF inline, links to the MP4 and both SRT files, one line on how
   to re-run (`pnpm demo:video`, needs Docker and ffmpeg).

## Acceptance

- [x] `pnpm demo:video` from a clean checkout (after setup) produces the four media files.
- [x] MP4 1280x720, 60-90 s, under 10 MB, two subtitle tracks; GIF plays inline on GitHub.
- [x] No credentials, personal data or personal domains in screenshots, captions or scripts.

## Gates

- [x] `pnpm format` and `pnpm format:check`, `pnpm check:docs`; no `build`.

## Notes

Owner decisions at dispatch replace parts of the above: 1440x900, 90-150 s, under 15 MB, title cards
per feature, English captions burned in, `.vtt` files (`oxbourse-demo.vtt`, `oxbourse-demo.vi.vtt`)
instead of SRT, sign-up by email and password instead of OTP, plus a poster, screenshots in
`docs/media/screenshots/` and a phone-sized clip.

Found while recording: admin ledger reconciliation reports `locked_holds` drift for every account
with an open futures position (the margin sits in `locked` with no hold row, LED-53). The
reconciliation run was left out of the video; it needs its own fix ticket.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m
