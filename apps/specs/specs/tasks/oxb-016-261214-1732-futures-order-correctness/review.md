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
mark prices without that header information. This remains outside OXB-16; the follow-up research
below prioritizes its delivery after correctness rather than expanding the current phases.

## Product research follow-up, 2026-12-14

### Method and limits

Compared official Bybit, OKX, Hyperliquid and Kraken documentation with the local futures screen,
native operations and actual stream payloads. Nielsen Norman Group's progressive-disclosure
guidance provides general UX context, not trading-specific demand data. No Oxbourse analytics,
interviews, production interactions or additional runtime verification were collected.

These are reasoned recommendations for the educational/self-hosted product. Documentation can
establish that a venue supports a workflow and how it behaves; it cannot establish which feature
will increase adoption or how often Oxbourse members will use it. Venue fee, trigger, funding and
position-mode policies are not interchangeable with Oxbourse's spec.

### Findings and minimum scope

1. **Member order/fill history: prioritize after correctness.** A member needs an explanation when
   an order disappears from Open Orders and a way to inspect price, fee and realized PnL. OKX
   exposes separate order/position/trading histories, and Kraken distinguishes balance and position
   log changes with fees, realized PnL and funding. Start with existing order/fill APIs, status,
   pagination and symbol filtering. A comprehensive position/billing statement or export is a
   separate scope, not implied by adding two tabs.
   Sources: [OKX history](https://www.okx.com/en-us/help/how-to-check-download-order-history-position-history-and-trading-history),
   [Kraken derivative logs](https://support.kraken.com/articles/360057072571-interpreting-the-logs-derivatives).

2. **Funding and price context: prioritize after correctness.** Funding changes account economics
   while a position is held; trigger/chart prices also need explicit identification. Hyperliquid
   pays funding hourly, while Oxbourse's current schedule is eight hours: preserve the venue's own
   rules. OKX explains that watching a last-price chart while a mark-price trigger is selected can
   make a trigger appear mistimed. Oxbourse's chart is index-based, so label that source rather
   than implying that a chart touch guarantees a trade or trigger.
   Sources: [Hyperliquid funding](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/funding),
   [OKX trigger-price explanation](https://www.okx.com/en-us/help/how-do-i-modify-take-profit-tp-and-stop-loss-sl).

3. **TP/SL management on an existing position: next position-management delivery.** OKX supports
   setting/updating protection from the positions table; Hyperliquid documents position-associated
   TP/SL separately from parent-order TP/SL, with different sizing/lifecycle semantics. Existing
   attached fields in Oxbourse's order form do not complete the later management workflow. Specify
   the create/cancel/replacement behavior, hedge side, size changes, failed updates and OCO lifecycle
   before adding controls. Chart dragging and extra trigger types are not prerequisites.
   Sources: [OKX TP/SL management](https://www.okx.com/en-us/help/how-do-i-modify-take-profit-tp-and-stop-loss-sl),
   [Hyperliquid TP/SL](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/take-profit-and-stop-loss-orders-tp-sl).

4. **Dedicated partial-close UI: useful, not universally required for a first release.** OKX
   Simple X-Perps explicitly omits manual partial closes while providing TP/SL and position-health
   information. This is a simplified mode of a different product, not evidence that active traders
   never need partial closes. Validate Oxbourse users' need before prioritizing dedicated controls;
   the existing quantity-based reduce-only path must still work correctly.
   Source: [OKX Simple X-Perps](https://www.okx.com/en-eu/help/simple-x-perps-faq).

5. **Calculator and advanced chart controls: defer.** Bybit's calculator estimates PnL, target
   price and average entry while explicitly excluding trading/funding fees. It is optional scenario
   planning and does not replace the admission preview in OXB-16. Put advanced options behind
   deliberate disclosure and validate task frequency before adding them to the main screen.
   Sources: [Bybit Calculator](https://www.bybit.com/en/help-center/article/Bybit-Calculator),
   [NN/G Progressive Disclosure](https://www.nngroup.com/articles/progressive-disclosure/).

### Repository readiness and contract gaps

- `apps/rust-api/crates/modules/futures/src/http/list_futures_order_history.rs` and
  `apps/rust-api/crates/modules/futures/src/http/list_futures_my_trades.rs` already expose paged,
  member-authenticated native history reads. The current screen has Positions/Open Orders only.
- `apps/rust-api/crates/modules/futures/src/app/mark_feed.rs`, `MarkTick::to_json`, actually emits
  symbol, atMs, markPrice, indexPrice and degraded. The frontend's
  `apps/web/app/features/futures-trade/composables/use-futures-live.ts` only reads markPrice.
  Index and freshness/degraded information can be consumed without changing the price formula.
- `apps/rust-api/crates/modules/futures/src/http/list_futures_funding_rates.rs` returns rates
  already settled and nextFundingTime. The internal `FundingFeed::estimate` in
  `apps/rust-api/crates/modules/futures/src/app/funding_feed.rs` is not a field of that response
  or the actual mark frame. MKD-25 describes a broader mark payload, so reconcile the spec and
  contract before wiring a forecast. Do not relabel the last settled rate as an estimate.
- `apps/rust-api/crates/modules/futures/src/http/place_futures_order.rs` accepts standalone
  TAKE_PROFIT/STOP_LOSS and closePosition; cancellation is also supported. A dedicated safe
  replacement/update operation has not been established by this review.
- `apps/web/app/features/futures-positions/account-ratio.ts` already computes cross account
  health. Improve the presentation of existing risk data rather than inventing another risk model.
- MKD-30 and XUI-23 currently require index candles for futures. Read-only overlays and clearer
  source labels are smaller changes than adding a perp market-candle pipeline.

### Delivery recommendation and user validation

Finish OXB-16 first. Next deliver order/fill history and price/funding context; follow with safe
position TP/SL management. Keep partial-close shortcuts, calculator, interactive chart mutations,
trailing stop and reverse-position controls deferred until target-user tasks justify them.

Validate with observed tasks: explain an ended order, reconcile its execution/fee/PnL, identify
the TP/SL trigger price, find the next funding time, and add/change position protection. Record
completion problems, misunderstanding and workarounds; do not infer demand from feature counts.
This research starts no study, contacts no members and installs no telemetry.

## Verification limits

No build, project test suite, PostgreSQL flow, live trade, crash/replay or deployment check ran as
part of the initial review. The final test phase must cover changed behavior rather than treating
existing task `done` labels or source-pattern assertions as behavioural proof.
