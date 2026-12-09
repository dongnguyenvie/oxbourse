---
title: "OXB-5.7 Web: binary trading screen"
id: OXB-5.7
kind: phase
plan: OXB-5
status: done
area: web
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-5-7
blocked_by: [OXB-5.5, OXB-4.8]
specs: [XUI-3, XUI-1, PAP-3]
created: 2026-12-09
updated: "2026-12-09"
order: 7
started: "2026-12-09"
finished: "2026-12-09"
minutes: 20
---

# OXB-5.7 Web: binary trading screen

Plan: [OXB-5](./plan)

## Goal

Members bet Up/Down with countdowns and see results live.

## Spec

XUI-3, XUI-1, PAP-3; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create:
- Modify:

## Steps

1. <!-- generator commands first where one covers it, then hand edits -->

## Acceptance

- [ ] <!-- checkable result -->

## Gates

- [ ] <!-- fast checks only: `pnpm gates:web`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)

Notes (OXB-5.7): also changed `apps/web/orval.config.ts` (member tags `binary`, `paper`), `features/chart` `CandleChart` (optional `strike` line), `APP_NAV`/nav icons, spec rule XUI-13. Book defaults to paper. Run on the real stack found three backend bugs (not fixed here): (1) no rustls CryptoProvider installed, so all index feeds panic and every round voids; (2) CORS `Access-Control-Allow-Headers` lacks `idempotency-key`, so `createTransfer` (also the wallet dialog) fails in browsers; (3) dev `AUTH_OTP_SECRET` empty in .env.example gives 500 on email OTP. Also: CORS allows `localhost` only, the OTP email says "Boilerplate".
- 2026-12-09 in-progress → done (Dong Nguyen) in 20m: Binary trading screen /app/trade/binary/:symbol: rounds, countdowns, Up/Down, decimal-safe stake, index chart with open-price line, orders, history, paper/live switch, EN/VI, nav link; run end to end (claim, Up order, lock, settle won)
