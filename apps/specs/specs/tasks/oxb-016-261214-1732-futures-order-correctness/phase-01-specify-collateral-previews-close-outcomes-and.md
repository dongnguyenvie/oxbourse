---
title: "OXB-16.1 Specify collateral previews, close outcomes and retry compatibility"
id: OXB-16.1
kind: phase
plan: OXB-16
status: done
area: spec
model: opus
brainstorm: no
priority: P1
owner: continuetostop
branch: futures/order-correctness-and-close-outcomes
blocked_by: []
specs: [RSK-7, RSK-10, RSK-12, XAP-2, XAP-5, XUI-14, XUI-22, XUI-23]
created: 2026-12-14
updated: "2026-12-16"
order: 1
started: "2026-12-16"
finished: "2026-12-16"
minutes: 0
---

# OXB-16.1 Specify collateral previews, close outcomes and retry compatibility

Plan: [OXB-16](./plan)

## Goal

Specify one unambiguous contract for futures collateral/percentage previews, close outcomes and
original-request retries. Implementation workers can proceed without inventing money rules.

## Spec

RSK-7, RSK-10, RSK-12, RSK-50, RSK-51, RSK-53; XAP-2, XAP-5; XUI-14, XUI-16, XUI-22, XUI-23.
Add new rule rows only where existing ones cannot express the preview; allocate IDs at execution.

## Files owned

- Modify: `apps/specs/specs/oxbourse/futures.md`
- Modify: `apps/specs/specs/oxbourse/trading-api.md`
- Modify: `apps/specs/specs/oxbourse/trading-web.md`
- Modify: this phase file and the plan's Decisions when recording the exact contract.
- Create: none; no implementation, migrations or generated outputs in this phase.

## Steps

1. Read `review.md` and the plan's selected design. Trace current admission, attached holds,
   `set_futures_leverage`, `rehold_orders` and `same_request`; retain the existing money rules.
2. Clarify that zero initial margin on a close does not waive its fee reserve. Define one-way
   reductions and reversals, hedge closes and percentage sizing: opening percentages budget
   collateral after a hypothetical leverage change; closing percentages size the reducible side.
3. Specify `previewFuturesOrder`, `POST /v1/futures/orders/preview`, tag `futures`, member auth.
   Use named request/response DTOs, exactly one of quantity or an integer 0..100 quantityPercent,
   and requested leverage. Define 0%/zero-affordable-size as no executable size, not a fake order.
   Fix the output fields and units for quantities, initial margin, fee reserves, attached reserves,
   leverage effects, free collateral, total cost and eligibility/refusal. Validate syntax normally;
   business refusal uses the existing codes and is distinct from network/preview failure.
4. Define deterministic lot rounding and maximal affordable size under the percentage budget,
   actual market caps/filters and tier bounds. A fee-only close still fails affordability when its
   fee cannot be held. Preserve the separation of requested and clipped reduce-only quantity.
5. State that preview creates no rows/holds/settings/commands. It uses one captured set of inputs,
   is an estimate, and does not reserve balance or promise a full market fill. Actual leverage and
   placement remain separately revalidated mutations; a failed placement does not undo a successful
   prior leverage change. UI must show that partial operation outcome and refresh account state.
6. Define close feedback for PENDING/NEW, PARTIALLY_FILLED, FILLED, REJECTED and terminal unfilled
   EXPIRED/CANCELED results. A timeout/unknown response keeps its original key; a resolved terminal
   attempt can be retried deliberately under a new key. Refresh authoritative positions/balances.
7. Specify versioned canonical original request storage on new orders: normalized decimals and
   defaults, side/mode, quantity, reduceOnly, TIF, trigger/working type, client id and attached TP/SL.
   Equivalent defaults compare equal; changed original quantity conflicts even after clipping/fills.
   Legacy rows compare strictly to stored normalized fields; an unreconstructable original oversized
   repeat may conflict and must not silently become a new attempt. No fabricated historic payloads.
8. Record the precise field names, units and legacy compatibility policy in this phase's Notes.
   Add links/rule IDs to the dependent phase notes with `pnpm task note` if their contract changes.

## Acceptance

- [ ] Preview DTOs, auth/refusals, units, 0% and no-affordable-size are fully specified.
- [ ] Initial margin, fee reserve, attached reserves and leverage effects are distinct.
- [ ] Opening/closing percentages, clipping, tiers and stale quotes have explicit semantics.
- [ ] Close statuses, ambiguous retries and legacy request identity have checkable rules.
- [ ] No risk formula, fee policy or applied migration is changed by this phase.

## Gates

- [ ] `pnpm gates:spec`
- [ ] `pnpm task check`
- [ ] Markdown formatted by hand; no tests, build, dev server or e2e in this phase.

## Notes

The user accepted the product scope; the plan already selected the technical design. Brainstorm
is `no`: write the concrete rules, and record any newly discovered product conflict before coding.

## Log

- 2026-12-16 todo → in-progress (continuetostop): implemented on futures/order-correctness-and-close-outcomes
- 2026-12-16 in-progress → done (continuetostop) in 0m: gates: gates:rust, gates:web, gates:spec, typecheck:all, test:rust:full pass
