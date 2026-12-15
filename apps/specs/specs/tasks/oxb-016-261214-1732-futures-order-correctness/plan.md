---
title: OXB-16 Futures order correctness and reliable close outcomes
id: OXB-16
kind: plan
priority: P1
owner:
specs: [FUT-4, FUT-9, FUT-12, FUT-13, FUT-21, RSK-7, RSK-10, RSK-12, RSK-53, XAP-2, XAP-5, XUI-14, XUI-22, XUI-23]
mode: coordinated
planBranch: plan/oxb-16
created: 2026-12-14
order: 16
updated: "2026-12-14"
---

# OXB-16 Futures order correctness and reliable close outcomes

## Overview

Make the futures screen's collateral preview, percentage sizing, close feedback and retries agree
with the gateway and ledger. Members must not be told that a rejected close succeeded, be blocked
from a valid reduction by an invented initial margin, or select 100% without reserving fees.
Evidence and verification limits: [review](./review).

The follow-up product research is recorded below and in [review](./review). Its recommendations
do not add implementation work to these five phases: finish correctness before extending the
futures screen's information and position-management features.

## Spec

- [Futures and risk](/specs/oxbourse/futures): FUT-4, FUT-9, FUT-12, FUT-13, FUT-21;
  RSK-7, RSK-10, RSK-12, RSK-50, RSK-51, RSK-53.
- [Trading API](/specs/oxbourse/trading-api): XAP-2 and XAP-5.
- [Trading web](/specs/oxbourse/trading-web): XUI-7, XUI-14, XUI-16, XUI-22, XUI-23.
- [Engineering](/specs/oxbourse/engineering): ENG-510, ENG-531, ENG-538, ENG-582,
  ENG-583, ENG-586, ENG-592, ENG-610.

Phase 1 specifies the preview and percentage budget, distinguishes zero opening margin from a
fee reserve, and defines close outcomes and legacy retry compatibility before code. Allocate new
rule IDs from the spec files then; this plan reserves no rule numbers.

## Design

### Options and choice

1. Extend the TypeScript calculator with positions, fees, bands, slippage, attached orders and
   leverage re-holds. Smaller initial API work, but duplicates admission and requires the same
   account inputs as the gateway.
2. **Chosen: authenticated, read-only `previewFuturesOrder` in the futures module.** Reuse the
   existing risk/money primitives for explicit-quantity and percentage previews; the web keeps
   syntax checks and reads the quote for collateral, size and refusal explanations.
3. Mutate leverage or place temporary holds during preview. Rejected: typing in a form must not
   move money, change account settings or append trading commands.

The preview accepts the order draft and requested leverage, with exactly one of `quantity` or
`quantityPercent`. Its result distinguishes requested/admitted size, opening/reducing size, initial
margin, parent fee reserve, attached TP/SL reserves, leverage top-ups/re-holds, total required funds,
available funds after the hypothetical leverage change, and eligibility/refusal information.
The spec phase fixes DTO names, amount units and the refusal shape. Amounts follow the existing
contract's decimal-string conventions; no floats or handwritten client payload types.

For openings, a percentage budgets the selected share of available collateral after simulating the
leverage change that submission performs. For reduce-only/hedge closes, a percentage selects the
reducible position size; fee affordability is still checked. Opposite one-way orders separate
closing lots from any opening excess. Price caps, rounding, attached holds and tier/filter bounds
must agree with the gateway. Preview has no trading side effects and is never a reservation or a
fill guarantee: final submission revalidates changed balance, mode, price and position inputs.
Preview failure never falls back to the incomplete old collateral check. Existing leverage and
placement mutations stay separate, with their separate outcomes visible.

Persist a versioned normalized original request on new gateway orders before admission clips size.
Compare it on retry instead of mutable order quantities. Legacy rows have conservative explicit
comparison rules because their original oversized quantity cannot be reconstructed. Native and
compat placement continue to use one admission path.

Read `docs/rust-api-architecture.md` and `docs/web-architecture.md`. Generators (inspect `--dry`
first and follow the printed instructions):

- `pnpm gen rust:operation futures previewFuturesOrder post /v1/futures/orders/preview`
- `pnpm gen rust:migration futures order_request_snapshot`
- `pnpm gen web:composable futures-trade use-order-preview --operation previewFuturesOrder --export`

Regenerate OpenAPI/Orval locally; generated contracts, services and dist files remain uncommitted.

## Sizing

| Unit | Size | Phase | Ownership |
|---|---|---|---|
| Preview, close and retry business contract | M | 1, spec | All business-spec edits; establishes rules before code |
| Original request identity and additive migration | M | 2, rust | Placement request persistence, `infra/mod.rs`, migration |
| Read-only preview and percentage sizing | L | 3, rust | New preview/planning files, HTTP wiring, leverage-planning extraction |
| Futures screen correctness | L | 4, web | Form and close dialog as one screen group; both locales have one owner |
| Behavioural regressions and integration | L | 5, test | Tests only; defects become separate fix phases |

Four waves: **1 → (2 + 3) → 4 → 5**. Phase 4 waits for both Rust phases so integration uses their
combined schema and contract. The Rust phases share no modified file: phase 2 owns placement and
persistence; phase 3 uses existing repository reads and risk methods and owns module/HTTP wiring
and any leverage-planning extraction. If a concrete shared edit becomes unavoidable, record its
owner and serialize the affected phases with `pnpm task set`. These are relative sizes, not time
promises. Existing generators and structure gates suffice; this introduces no stack or dependency.

## Decisions

- Owner accepted this scope on 2026-12-14: collateral/100% sizing, valid reductions, close feedback
  and idempotent retries, followed by a separate test phase before a new futures feature.
- This change is planning only. Every implementation phase stays `todo`; no workers are started.
- Backend preview is the technical choice for this scope. Keep RSK-7 fee reservation, existing
  risk formulas, tier rules, cross/hedge semantics and final admission checks.
- Ambiguous placement outcomes keep the same attempt key; do not automatically create a new
  attempt after a timeout. A deliberate retry after a resolved terminal outcome is distinguished.
- The snapshot migration is additive. Never edit an applied migration or invent historic input.
- Future implementation is coordinated on `plan/oxb-16`; this planning change deploys no product.
- Owner instruction after the initial planning commit: edit planning files only when requested;
  do not create another commit, push, sync, start workers or deploy without an explicit request
  for that action. Task workflow instructions do not override this instruction.

## Research-backed follow-up priorities

Research date: 2026-12-14. The assessment combines official exchange documentation with the local
source, for Oxbourse's educational/self-hosted web scope. Feature presence on another venue is
evidence of a workflow, not proof of Oxbourse user demand; no usage analytics, interviews or live
deployment checks were collected. Detailed sources and counterexamples are in [review](./review).

### Next delivery after OXB-16: history and price/funding context

| Capability | Minimum useful scope | Existing support and remaining work |
|---|---|---|
| Order History and Trade History | Per-symbol member orders and fills, pagination, status/rejection reason, execution prices, fees and realized PnL; link a fill to its order | `listFuturesOrderHistory` and `listFuturesMyTrades` already exist. Primarily web integration; do not present per-fill realized PnL as a fully reconciled position result including funding. |
| Price context | Last, mark and index clearly distinguished; identify the chart as index candles and identify the TP/SL trigger source; expose missing/stale/degraded data | `MarkTick::to_json` already emits indexPrice, atMs and degraded, while `useFuturesLive` only consumes markPrice. Add frontend consumption and states without changing price/risk formulas. |
| Funding context | Next funding time/countdown, settled funding history, and a clearly labelled estimate only when its actual source is exposed | `listFuturesFundingRates` provides history and nextFundingTime. `FundingFeed::estimate` exists internally, but neither the current native history response nor the actual mark frame exposes that estimate. Reconcile spec/contract and add a supported source before displaying an estimated rate. |

XUI-5 already calls for index/funding context. The actual mark payload and the broader MKD-25
description differ, so follow-up specification must describe the implemented fields accurately.
An old settled rate is never relabelled as the next estimated rate, and a missing rate is not zero.

### Subsequent delivery: manage TP/SL on open positions

Show existing protection and allow a member to add, remove or update TP/SL from a position row.
Keep the current MARK/LAST triggers and reduce-only/hedge rules. The backend already supports
standalone TP/SL order types and cancellation; a safe replacement/update flow still needs an exact
contract. Do not describe cancel-then-create as atomic or leave failed replacement behavior undefined.
Define position changes, partial fills, OCO sibling behavior and failed updates before implementation.

### Deferred until user evidence justifies them

| Capability | Decision and reason |
|---|---|
| Dedicated partial-close controls | Useful for active position management, but not a first-release requirement. OKX Simple X-Perps omits manual partial closes; that is a counterexample to universal necessity, not a contract model for Oxbourse. Validate demand for quantity/25/50/75/100% controls. |
| PnL/ROI/target-price calculator | Optional planning tool. OXB-16's admission/cost preview has priority; a calculator must declare its fee/funding assumptions and is not a substitute for that preview. |
| Chart overlays and dragging orders/TP/SL | Clear source/trigger labels come first. Read-only overlays may follow; chart-based mutations add synchronization/error cases. Switching to perp trade candles requires an explicit change to MKD-30/XUI-23 and the data path. |
| Trailing stop, reverse position and advanced execution types | No current Oxbourse user evidence justifies adding these to this effort. Trailing stop is explicitly outside the existing futures spec. |

The remaining validation is a small user-task study: can a member explain why an order ended,
reconcile a fill's fee/PnL, identify which price triggers protection, find the next funding time,
and add/change protection on an existing position? Observe failures and workarounds before promoting
deferred conveniences into implementation. No user study or telemetry collection is started here.

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-16.1](./phase-01-specify-collateral-previews-close-outcomes-and) | Specify collateral previews, close outcomes and retry compatibility | spec | opus | no | — |
| [OXB-16.2](./phase-02-persist-original-futures-requests-and-enforce) | Persist original futures requests and enforce retry identity | rust | opus | no | OXB-16.1 |
| [OXB-16.3](./phase-03-add-read-only-futures-collateral-preview) | Add read-only futures collateral preview and percentage sizing | rust | opus | no | OXB-16.1 |
| [OXB-16.4](./phase-04-integrate-accurate-futures-sizing-and-reliable) | Integrate accurate futures sizing and reliable close feedback | web | opus | no | OXB-16.2, OXB-16.3 |
| [OXB-16.5](./phase-05-test-futures-collateral-close-outcomes-and) | Test futures collateral, close outcomes and idempotent retries | test | sonnet | no | OXB-16.1, OXB-16.2, OXB-16.3, OXB-16.4 |
<!-- phases:end -->

## Success criteria

- [ ] Rejected closes show their reason; pending, partial, expired/cancelled and filled outcomes
  are distinct, with refreshed positions/balances and no false claim of a complete close.
- [ ] In an unchanged supported state, 100% fits every required hold, including parent/attached
  fee reserves; the next lot exceeds its budget or a documented market/tier bound. No affordable
  size is an explicit state rather than an invalid submission.
- [ ] One-way reduction/reversal and reduce-only/hedge closes reserve initial margin only for
  opening lots and display fees even when opening margin is zero.
- [ ] Preview writes no orders, holds, settings or commands. Requested leverage accounts for
  top-ups/re-holds; actual submission still revalidates changed inputs.
- [ ] New requests compare original normalized quantity even after clipping/fills; identical
  retries post once, different payloads conflict, and legacy limitations are documented.
- [ ] EN/VI, phone/desktop, loading, failed, stale and refused states are covered.
- [ ] Targeted web and HTTP/database regressions check actual holds and ledger entries; skipped
  database suites are never counted as passing coverage. All final gates pass.

## Out of scope

- History tabs, funding/index header/countdown and position TP/SL management are follow-up work
  as prioritized above; they are not added to OXB-16's five implementation/test phases.
- Dedicated partial-close controls, calculator, chart overlays/dragging, chart-source changes,
  redesign and new order types.
- New engines, PnL/funding/liquidation formula changes and certification of the whole exchange.
- Spot, binary, copy trading, chain/wallet features and OXB-2.16 shutdown work.
- Production data operations, deployment, dependency upgrades and load/performance projects.

## Open questions

- No owner product decision blocks planning. Phase 1 must specify exact preview fields and legacy
  retry rules before implementation consumes them.
- The initial review did not run database or crash/replay suites. Phase 5 records commands,
  environment, skips and results rather than treating task statuses as proof.
- New defects become fix phases, not quiet expansion of a dispatched ticket.
- Follow-up capability priorities are a research recommendation. Their DTOs, acceptance criteria,
  task IDs and estimates are not yet an implementation plan; create scoped tasks after OXB-16.
