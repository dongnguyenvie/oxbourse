---
title: OXB-16.2 Persist original futures requests and enforce retry identity
id: OXB-16.2
kind: phase
plan: OXB-16
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: continuetostop
branch: futures/order-correctness-and-close-outcomes
blocked_by: [OXB-16.1]
specs: [FUT-9, FUT-12, XAP-2, ENG-400, ENG-586]
created: 2026-12-14
updated: "2026-12-16"
order: 2
started: "2026-12-16"
finished: "2026-12-16"
minutes: 0
---

# OXB-16.2 Persist original futures requests and enforce retry identity

Plan: [OXB-16](./plan)

## Goal

New futures gateway orders remember their original request before admission clips size, and a
reused idempotency key cannot hide a changed quantity. Existing rows have a defined safe fallback.

## Spec

FUT-9, FUT-12, XAP-2, ENG-400, ENG-586 and the legacy/canonicalization rules of OXB-16.1.

## Files owned

<!-- check:docs absent: apps/rust-api/crates/modules/futures/src/infra/order_request.rs -->

- Create: one new migration from `pnpm gen rust:migration futures order_request_snapshot`.
- Create: `apps/rust-api/crates/modules/futures/src/infra/order_request.rs`, if needed for snapshot persistence.
- Modify: `apps/rust-api/crates/modules/futures/src/app/place_futures_order.rs`
- Modify: `apps/rust-api/crates/modules/futures/src/infra/mod.rs`
- Modify: this phase file only for task state, evidence and completion notes.
- Shared wiring owner: this phase alone edits `infra/mod.rs`; OXB-16.3 owns app/HTTP/lib wiring.

## Steps

1. Read OXB-16.1's final identity and legacy rules; inspect every futures OrderRow/NewOrderRow
   constructor, native/compat placement, attached children and trigger projection consumers.
2. Generate an additive migration. Store a nullable versioned canonical request (JSONB or the
   exact equivalent selected by the spec) on `futures_orders`; new gateway rows populate it in the
   same transaction as their order/hold. Applied migrations remain untouched; legacy rows stay null.
3. Normalize decimal values, omitted defaults and the requested position side before comparing.
   Retain the original requested quantity before the gateway clips it, and preserve caller intent
   when hedge admission derives reduce-only. Never include auth headers, signatures or credentials.
4. Replace the blanket `resized || ...` exception with canonical-original equality for new rows.
   A repeated request returns the existing order as it now stands; a changed original quantity or
   any other contracted request field returns `IDEMPOTENCY_CONFLICT`, including after fills/expiry.
5. Implement the specified conservative legacy comparison. Do not invent an oversized old request
   from a smaller admitted quantity or automatically place a replacement under a new key.
6. Keep concurrent insert handling atomic: the unique member/key winner is re-read and compared;
   the losing transaction leaves no second order/hold. Update internal/attached constructors within
   these owned files without changing the engine/projector semantics or exposing internal snapshots.
7. Apply the migration to the worker's disposable local DB, inspect schema status and record it.
   Run fast gates only; the final test phase performs race and HTTP/database regressions.

## Acceptance

- [ ] Same normalized original request returns one order without another hold or command.
- [ ] Different original quantity conflicts for reduce-only and hedge closes, including clipped
  originals and orders that have since partially filled or ended.
- [ ] Decimal/default equivalents and attached TP/SL/position-side differences obey the spec.
- [ ] Legacy rows follow the documented fallback; rollout requires no destructive backfill.
- [ ] Native and compat routes retain the common placement path and existing response shapes.

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm check:migrations`
- [ ] `pnpm --filter rust-api check:user-data`
- [ ] `pnpm task check`
- [ ] No tests, build, dev server or e2e in this implementation phase.

## Notes

The review established the comparison bypass from source; PostgreSQL reproduction is still owed
by OXB-16.5. No cross-module table access or foreign keys are introduced. Any necessary file outside
this ownership is agreed and recorded before editing, so the parallel preview phase stays disjoint.

## Log

- 2026-12-16 todo → in-progress (continuetostop): implemented on futures/order-correctness-and-close-outcomes
- 2026-12-16 in-progress → done (continuetostop) in 0m: gates: gates:rust, gates:web, gates:spec, typecheck:all, test:rust:full pass
