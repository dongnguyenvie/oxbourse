---
title: "OXB-11.2 Faucet web: top-up dialog, demo banner, admin page"
id: OXB-11.2
kind: phase
plan: OXB-11
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-11-2
blocked_by: [OXB-11.1]
specs: [FCT-5, FCT-10, FCT-12, FCT-20, FCT-21, FCT-22]
created: 2026-12-09
updated: "2026-12-09"
order: 2
started: "2026-12-09"
finished: "2026-12-09"
minutes: 4
---

# OXB-11.2 Faucet web: top-up dialog, demo banner, admin page

Plan: [OXB-11](./plan)

## Goal

The web shows the demo faucet: a top-up dialog on the wallet screen and a demo banner when `faucetStatus.enabled`, and an admin page `/admin/faucet` (stats, pause switch, grant form) for `exchange:faucet_grant`.

## Spec

FCT-5, FCT-10, FCT-12, FCT-20..23 ([Demo faucet](/specs/oxbourse/faucet)). Contract from OXB-11.1:

- Member (tag `faucet`): `faucetStatus` (`GET /v1/faucet`, no session: `{ enabled, paused, assets[{ asset, assetId, perRequestMax, dailyMax }] }`), `createFaucetTopup` (`POST /v1/faucet/topups`, `Idempotency-Key` header, body `{ asset, amount }`, 201 `{ grant, replayed }`).
- Staff (tag `admin-faucet`, permission `PermissionKey.EXCHANGE_FAUCET_GRANT`): `adminGrantFaucet` (`POST /v1/admin/faucet/grants`, `Idempotency-Key`, `{ memberId, asset, amount }`), `adminGetFaucetStats` (`GET /v1/admin/faucet/stats`), `adminSetFaucetPaused` (`PUT /v1/admin/faucet/paused`, `{ paused }`, returns the stats).
- Error codes: `FAUCET_DISABLED`, `FAUCET_PAUSED`, `FAUCET_ASSET_UNAVAILABLE`, `FAUCET_LIMIT_EXCEEDED` (extra `limit`, `remaining`), `RATE_LIMITED` (`retryAfterSeconds`), `IDEMPOTENCY_CONFLICT`, and `WITHDRAWALS_DISABLED_DEMO` on `createWithdrawal`. Core: `FaucetGrantSource`, `FAUCET_RATE_LIMIT`, `FAUCET_RATE_WINDOW_S`; ledger entry kind `faucet`.

## Brainstorm

<!-- Only when `brainstorm: yes`: before any code, 2–3 options with trade-offs, the one chosen and
     why. Delete this section when `brainstorm: no`. -->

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
- 2026-12-09 in-progress → done (Dong Nguyen) in 4m: Faucet web: top-up dialog, demo banner, withdraw disabled in demo, admin /admin/faucet page (stats, pause, grant), EN/VI copy for FAUCET_* codes, FCT-25
