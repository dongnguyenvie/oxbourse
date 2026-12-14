# Futures correctness review that prompted OXB-16

Reviewed local HEAD `ee7101aa` on 2026-12-14. This is a focused source review of the futures
screen and gateway/risk dependencies, not certification of the exchange or deployed site.
The deployed URL was not readable with the web tool; no production account was used.

## Reproduced in isolated frontend execution

The review loaded the current TypeScript money/decimal/validation functions with Node's type
stripping and executed the close dialog's current `confirm` function with a stubbed API result.
These are isolated checks, not HTTP/database or browser reproductions.

1. **A rejected close produces a success alert.**
   `apps/web/app/features/futures-positions/components/close-position-dialog.vue`, `confirm`,
   accepts any truthy result from `closeAtMarket`, which returns the placement response wrapper.
   With `{ order: { status: 'REJECTED', rejectReason: 'no_liquidity' } }`, it emitted
   `futuresPositions.close.sent` with `status: success`, closed the dialog and emitted `done`.
   XUI-23 requires an engine rejection's reason instead of a sent message.

2. **100% sizing does not reserve the placement fee.**
   `apps/web/app/features/futures-trade/order-validation.ts`, `sizeForPercent` and `marginNeeded`,
   with 100 USDT available, price 100, 10x, tick 0.1 and step 0.001, returned quantity 10.000,
   initial margin 100 USDT and no frontend issue. At 5 bps the backend's RSK-7 formula adds
   0.5 USDT taker reserve, for 100.5 USDT total. This backend comparison is arithmetic traced
   through `crates/engines/risk/src/margin.rs`, not an observed placement API refusal.

3. **A one-way pure reduction is blocked as if it opened the whole size.**
   A SELL LIMIT of 1 unit at 100 and 10x, `reduceOnly: false`, with 0.1 USDT available,
   returned `NOT_ENOUGH` because the frontend demanded 10 USDT initial margin. Given an existing
   LONG of 1 unit, the backend's `opening_lots` is zero and its fee reserve is 0.05 USDT.
   The validation function receives no position state. Backend acceptance remains subject to
   the other normal filters and was not exercised over HTTP during this review.

## Source evidence requiring integration regressions

4. **Original quantity is not compared on non-conditional reduce-only retries.**
   `apps/rust-api/crates/modules/futures/src/app/place_futures_order.rs`, `same_request`, sets
   `resized` for every such request and uses `resized || stored_quantity == asked_quantity`.
   Thus changing quantity under the same key bypasses comparison; this also applies after
   hedge closes are normalized to reduce-only. It accommodates admission clipping but cannot
   distinguish a genuine repeat from a different original request (XAP-2). Verify through the
   gateway/router with PostgreSQL, including legacy rows that have no original payload.

## Spec clarification needed

- XUI-22's statement that a close needs no margin must distinguish opening initial margin from
  the taker fee hold required by RSK-7 and `check_order`.
- Define percentage sizing for openings versus reductions and requested leverage changes.
- A quote cannot promise admission after balances/prices/positions/modes change, or a complete
  market fill on a thin book. Unknown placement outcomes keep their existing attempt key.

## Deferred observation

XUI-5 asks for index/funding information and a countdown; the screen currently displays last and
mark prices without that header information. This is outside OXB-16, as agreed with the owner.

## Verification limits

No build, project test suite, PostgreSQL flow, live trade, crash/replay or deployment check ran as
part of the initial review. The final test phase must cover changed behavior rather than treating
existing task `done` labels or source-pattern assertions as behavioural proof.
