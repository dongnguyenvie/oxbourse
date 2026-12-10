---
title: "OXB-15.4 Futures orders: margin at fill, reduce-only fires, OCO siblings, idempotent repeats"
id: OXB-15.4
kind: phase
plan: OXB-15
status: done
area: rust
model: opus
brainstorm: yes
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-4
blocked_by: [OXB-15.1, OXB-15.3]
specs: [RSK-7, FUT-4, FUT-5, FUT-8, FUT-10, FUT-13, FUT-19, RSK-53, XAP-2]
created: 2026-12-10
updated: "2026-12-10"
order: 4
started: "2026-12-10"
finished: "2026-12-10"
minutes: 18
---

# OXB-15.4 Futures orders: margin at fill, reduce-only fires, OCO siblings, idempotent repeats

Plan: [OXB-15](./plan)

## Goal

A fill never opens a position with less initial margin than its leverage requires, fired reduce-only orders never flip a one-way position, an OCO sibling expires only when its partner really fired, and an idempotent repeat compares every field.

## Owner decision (2026-12-10)

Cap the opening lots of a fill at what its hold covers; the rest of the order is cancelled.

Added by the coordinator (from OXB-15.3): a liquidation close stored twice in the event log (resent
after the duplicate window) still fills the makers against a side settlement then refuses as
reduce-only, leaving makers with positions that have no counterparty. Make the duplicate harmless
at its source: the engine or the projector drops a command whose message id was already applied,
using a durable applied-id record (not the log's time window), and settlement never leaves one side
of a fill booked. A DB test appends the same liquidation close twice and checks positions and the
ledger stay balanced.

## Spec

RSK-7, FUT-4, FUT-5, FUT-8, FUT-10, FUT-13, FUT-19, RSK-53, XAP-2; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Brainstorm

Margin at fill (owner: cap). The matching engine has no positions or holds, so a fill it matched is
a trade on both sides: capping one side in the projector would leave the counterparty a position
without one (the same defect as the duplicate liquidation close). Options: (a) cap in the projector
(refused: unbalanced positions); (b) take the missing margin from `available` at the fill (not the
owner's choice; takes funds the member never committed); (c) cap where the module decides a size,
and cancel the rest. Chosen (c): a fired conditional order is sized at its fire to what its hold
covers against the position then (`insufficient_margin` at zero); a resting order whose position
changed (a fill of another order, a liquidation, an ADL) is cancelled when its hold no longer covers
its unfilled lots (RSK-7, FUT-13, with the ⌈⌉ rounding slack of the fills it paid). A fill the
engine matched before that cancel reached the book is booked in full; the rest of the order is
cancelled. Reduce-only fires are sized under the position lock counting every working reduce-only
order (pending included), so concurrent mark and last passes cannot flip a one-way position; a
one-way reduce-only fill the projector receives is booked in full for the same reason (balance).

Duplicate liquidation close: the engine is shared with spot and keeps no applied-id state (a new
snapshot field would change the codec format), so the durable record is the projector's
`futures_liquidation_orders` (symbol, order id → first record): a later record with the same
liquidation order settles none of its fills on either side, and the risk service does not resend a
close the projector recorded. A liquidation fill on a position it does not close settles neither
side; one larger than the position settles both at the position's size.

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P1** The hold is sized once at admission against the position then (`apps/rust-api/crates/modules/futures/src/app/risk_engine.rs:102-136`; `margin.rs:291` `opening_lots(position, …)`); at the fill `settle_fill` takes `hold_left.min(im_open + fee)` (`apps/rust-api/crates/modules/futures/src/domain/position.rs:191`), and a fired trigger keeps its hold as placed (`triggers.rs` `apply_triggers`). With a 1 BTC short, a buy of 1.5 at 10× holds margin for 0.5 BTC; if the short is closed by another order, liquidation or ADL, the buy opens a 1.5 BTC long on 0.5 BTC of margin (~30×, above the bracket). FUT-13 ("at most what it has left") permits it: needs a rule.
- **P1** `TriggerBook::on_tick` sizes against the stored position less only the orders fired on the same tick; mark ticks (`follow_marks`) and last ticks (`follow_ends`) run concurrently; `reduce_only_excess_on` skips `pending` orders (`apps/rust-api/crates/modules/futures/src/domain/risk_loop.rs:367`); the projector does not cap a one-way reduce-only fill. A 1-lot long with a MARK stop and a LAST stop of 1 lot each flips to a 1-lot short. RSK-53 accepts the race only in hedge mode.
- **P2** `apps/rust-api/crates/modules/futures/src/app/triggers.rs:247` skips a `Fire` whose row is no longer `untriggered` (e.g. the member just cancelled the TP) but still applies the `Expire{Oco}` of its sibling (`:229`): the position loses its SL (FUT-8, FUT-19).
- **P3** `place_futures_order.rs:44-73` `same_request` ignores `takeProfitPrice` / `stopLossPrice`; `repeated_margin` ignores `positionSide` in hedge mode: a repeat with other values returns the first order instead of `IDEMPOTENCY_CONFLICT` (XAP-2).

## Expected

Brainstorm: cap opening lots at what the hold covers vs re-admit at fire time / on position change; write the chosen rule into FUT-13 and RSK-7. Count pending reduce-only orders when sizing a fire and cap one-way reduce-only fills. Expire an OCO sibling only on a real fire. Compare TP/SL and `positionSide` in repeats.

## Files owned

- Modify: `apps/rust-api/crates/modules/futures/src/app/{risk_engine,triggers}.rs`, `apps/rust-api/crates/modules/futures/src/domain/{position,margin}.rs`, `apps/rust-api/crates/modules/futures/src/domain/orders.rs` (TriggerBook), `apps/rust-api/crates/modules/futures/src/domain/risk_loop.rs` (`reduce_only_excess_on` only), `apps/rust-api/crates/modules/futures/src/app/place_futures_order.rs` (`same_request`, `repeated_margin` only), `apps/specs/specs/oxbourse/futures.md` (FUT-13, RSK-7, FUT-19)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).
- [ ] Finding 4 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 18m: margin at fill capped where the module sizes: a fired order sized to what its hold covers (insufficient_margin), a resting order cancelled when a position change leaves its hold short (RSK-7, FUT-13); reduce-only fires sized under the position lock counting pending/resting reduce-only (FUT-10); OCO sibling expires only on a real fire (FUT-8); repeats compare TP/SL and positionSide (XAP-2); liquidation order applied once via futures_liquidation_orders, a duplicate close settles neither side, a refused liquidation side settles no maker (RSK-25, RSK-28)
