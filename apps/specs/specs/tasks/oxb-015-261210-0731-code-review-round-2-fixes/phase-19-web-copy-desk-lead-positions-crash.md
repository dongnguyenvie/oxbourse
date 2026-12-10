---
title: "OXB-15.19 Web copy desk: lead positions crash, apply as lead, uncaught actions"
id: OXB-15.19
kind: phase
plan: OXB-15
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-19
blocked_by: [OXB-15.18]
specs: [XUI-7, XUI-21, ENG-302, ENG-531]
created: 2026-12-10
updated: "2026-12-10"
order: 19
started: "2026-12-10"
finished: "2026-12-10"
minutes: 8
---

# OXB-15.19 Web copy desk: lead positions crash, apply as lead, uncaught actions

Plan: [OXB-15](./plan)

## Goal

A lead with an open position can use `/app/copy/lead`, a member can apply as a lead from the web, and copy actions never throw into the template.

## Spec

XUI-7, XUI-21, ENG-302, ENG-531; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P1** `apps/web/app/features/copy-desk/components/lead-trading-panel.vue:141-145` passes `p.unrealizedPnl` to `trend()`/`usdt()` (`copy-desk-format.ts:11,25`, `BigInt(minor)`), but the field is a decimal string (`apps/rust-api/crates/modules/futures/src/app/view.rs:264` via `apps/rust-api/crates/app/src/adapters/copytrading_desk.rs:81`): `BigInt("12.345")` throws and `/app/copy/lead` breaks once the lead holds a position.
- **P1** `applyLeadTrader` is never called; `apps/web/app/features/copy-desk/components/lead-desk-panel.vue:118` says "Apply to become a lead trader…" with no form or link: the lead half of the copy demo is a dead end. XUI-21 has no apply form either (write it, ENG-531).
- **P2** `apps/web/app/features/copy-*/composables/use-my-copies.ts` `moreShares` and load-more throw uncaught from the template; copy actions return `boolean` or throw (ENG-302). Leaderboard period/sort and copy limits live in features, not `packages/core` (ENG-104, ENG-240).
- **P3** Copy panels show raw `max_loss`, `o.type`, `p.direction`; the lead's "earned" total sums only the first 100 profit shares; lead tables have no `<thead>`.

## Expected

Decimal display for decimal fields as `futures-positions-table.vue` does; an apply form calling `applyLeadTrader` (XUI-21 written); actions return a result type and surface errors; enums and limits in `packages/core`; labels from i18n.

## Files owned

- Modify: `apps/web/app/features/copy-desk/**`, `apps/web/app/features/copy-leaderboard/**`, `apps/web/app/features/copy-*/composables/use-my-copies.ts`, `packages/core/src/` (copy enums and limits), `apps/web/i18n/locales/{en,vi}.json` (copy keys), `apps/specs/specs/oxbourse/trading-web.md` (XUI-21)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).
- [ ] Finding 4 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm --filter web check-types`
- [ ] `pnpm check:api:web`
- [ ] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 8m: Lead positions show the decimal PnL; apply form on the lead desk (XUI-21 written); copy actions return ApiFailure|null; copy enums and limits in packages/core (Rust enum mirror, limits in check:enums); labels and table headers; earned total over every page. apps/web/tests/copy-desk.test.mjs 5/5 (fails before). gates:rust, gates:web, check:api:web, lint:spec pass; cargo test oxb_kernel_core 11 passed, no DB suite in the touched crate.
