---
title: OXB-16.3 Add read-only futures collateral preview and percentage sizing
id: OXB-16.3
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
specs: [FUT-4, FUT-9, RSK-7, RSK-10, RSK-12, RSK-50, RSK-51, RSK-53, ENG-592]
created: 2026-12-14
updated: "2026-12-16"
order: 3
started: "2026-12-16"
finished: "2026-12-16"
minutes: 0
---

# OXB-16.3 Add read-only futures collateral preview and percentage sizing

Plan: [OXB-16](./plan)

## Goal

Expose a side-effect-free futures quote for explicit quantities and percentage sizing, using the
same price caps, rounding and money/risk rules as final admission instead of a second frontend model.

## Spec

FUT-4, FUT-9, FUT-12, RSK-7, RSK-10, RSK-12, RSK-50, RSK-51, RSK-53, ENG-592 and OXB-16.1's
preview contract. Read its final DTO/refusal decisions before implementation.

## Files owned

<!-- check:docs absent: apps/rust-api/crates/modules/futures/src/app/preview_futures_order.rs -->
<!-- check:docs absent: apps/rust-api/crates/modules/futures/src/http/preview_futures_order.rs -->
<!-- check:docs absent: apps/rust-api/crates/modules/futures/src/app/order_preview.rs -->

- Create: `apps/rust-api/crates/modules/futures/src/app/preview_futures_order.rs`
- Create: `apps/rust-api/crates/modules/futures/src/http/preview_futures_order.rs`
- Create: `apps/rust-api/crates/modules/futures/src/app/order_preview.rs` for immutable account inputs and planning.
- Modify: `apps/rust-api/crates/modules/futures/src/app/mod.rs`
- Modify: `apps/rust-api/crates/modules/futures/src/http/mod.rs`
- Modify: `apps/rust-api/crates/modules/futures/src/lib.rs` only if schema/wiring requires it.
- Modify: `apps/rust-api/crates/modules/futures/src/app/set_futures_leverage.rs`
- Modify: `apps/rust-api/crates/modules/futures/src/app/risk_loop.rs` for shared leverage/re-hold planning.
- Modify: this phase file; generated OpenAPI/Orval outputs stay untracked.
- Do not modify OXB-16.2's placement, infra persistence or migration files. Use existing repository
  reads; record and serialize ownership if an additional repository edit proves necessary.

## Steps

1. Generate the operation with `pnpm gen rust:operation futures previewFuturesOrder post
   /v1/futures/orders/preview`; follow its printed wiring steps and replace TODO spec references.
2. Capture market filters/reference prices, member mode, both hedge sides when relevant, current
   positions/orders/holds and available collateral into immutable inputs. Use module-owned reads
   and the Funds port, never direct ledger SQL. Absent positions are synthesized flat in memory;
   preview must not call helpers that create position/mode rows or change settings.
3. Quote requested leverage by sharing pure planning with `set_futures_leverage` and re-holds:
   include top-ups for every affected side and the existing orders' exact release/re-hold effects.
   Preserve tier/liquidatable-position checks and intermediate affordability, not merely net cost.
   The mutation still applies its locks/writes through the existing path; preview applies no plan.
4. Reuse OrderRequest filters, risk admission/order_margin, market caps and fixed-point helpers.
   Split opening/reducing quantities, preserve reduce-only clipping, and quote the parent hold plus
   each attached TP/SL fee hold. Account for minimum notional, tick/step, tiers, hedge mode and
   reduce-only markets. No initial margin is attributed to lots that only close a position.
5. For percentage requests, find the maximum whole-lot eligible size within the specified budget
   or position fraction. Return no affordable size explicitly. Bound the search by checked integer
   ranges and market/tier limits; never enumerate unbounded lots or use float arithmetic. The next
   lot must exceed the budget/bound, and final cost is always recomputed at the selected size.
6. Return named request/response schemas, member auth and documented problem/refusal codes.
   Distinguish an ineligible draft from a failed preview. Include the calculation time/input
   identity specified by phase 1; do not suggest that a quote reserves funds or commands.
7. Generate the contract and client layer with `pnpm generate`. Confirm the new operation is in
   the existing `futures` tag; leave all generated files uncommitted. Hand phase 4 the concrete DTOs
   and record any contract correction through the spec phase owner before changing scope.

## Acceptance

- [ ] Unchanged-input preview totals equal the gateway's initial/fee/attached hold requirements.
- [ ] Existing long/short, one-way reduction/reversal, reduce-only clipping, hedge open/close,
  cross/isolated and changed-leverage cases use the correct position and budget.
- [ ] 100% includes all reserves; tiny balances/step rounding/tier bounds return a valid maximum
  or an explicit no-affordable-size/refusal, not a fabricated executable quantity.
- [ ] Repeated preview creates no order, ledger entry, hold, position row, mode row or engine command.
- [ ] No second money formula appears in the web, and final admission remains authoritative.

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm --filter rust-api check:schema-names`
- [ ] `pnpm --filter rust-api check:enums`
- [ ] `pnpm check:generated`
- [ ] `pnpm task check`
- [ ] No tests, build, dev server or e2e in this implementation phase.

## Notes

This is a quote, not a matching-engine simulation or a transaction rollback used to emulate writes.
A market fill may be partial; state may change before actual submission. Preserve the existing
fee, leverage, cross/hedge and risk policies. The final test phase proves side-effect freedom and
unchanged-state agreement with the real gateway rather than trusting duplicated expected formulas.

## Log

- 2026-12-16 todo → in-progress (continuetostop): implemented on futures/order-correctness-and-close-outcomes
- 2026-12-16 in-progress → done (continuetostop) in 0m: gates: gates:rust, gates:web, gates:spec, typecheck:all, test:rust:full pass
