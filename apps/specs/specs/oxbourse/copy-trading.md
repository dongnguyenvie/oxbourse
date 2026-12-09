---
title: Copy trading
description: Lead traders, copiers, the order mirroring engine, profit sharing, leaderboards and staff moderation; futures first.
order: 43
prefixes: [CPY]
covers: 'Lead trader application and profile, public stats, copier modes and copy wallets, risk controls, order mirroring, profit share with high-water mark, leaderboards, admin moderation, the lead portfolio desk (funding, trading, slippage cap)'
---

# Copy trading

Ships after futures v1 (EXC-1) on USDT-M perps; spot copy is a later phase (CPY-60). Module
`crates/modules/copytrading` and service `copier` (the mirroring engine). All money moves are ledger
entries only (WAL-0).

## Lead traders

| ID | Rule |
|---|---|
| CPY-1 | A member applies to be a **lead trader** (nickname, bio, avatar through `files`); requirements: account ≥ 30 days, futures wallet ≥ `LEAD_MIN_BALANCE`, ≥ 10 closed futures trades. Staff approve or reject (CPY-50). |
| CPY-2 | A lead trader trades from a dedicated **lead portfolio** (its own futures sub-account funded by internal transfer, LED-30), so copied activity is separated from personal trading. |
| CPY-3 | Portfolio settings: public or private (private = joinable only with an invite code), max copiers (default 100, staff cap 1000), min copy amount, profit share rate (0–20 %, default 10 %), symbols allowed. |
| CPY-4 | Public stats, recomputed every 5 minutes from ledger and fills: ROI and PnL (7d, 30d, 90d, all), max drawdown (MDD) on daily equity, win rate on closed positions, AUM (Σ copier copy-wallet equity), copier count, trading days, and the open positions when the portfolio shows them. Stats never include copiers' identities. |
| CPY-5 | Operations of the member (tag `copytrading`, member bearer): `applyLeadTrader` (`POST /v1/copy/lead-applications`: `nickname` 3–32 characters after trimming, `bio` at most 500, optional `avatarFileId` of the `files` module) answers 201 with the pending application; `getMyLeadApplication` (`GET /v1/copy/lead-applications/me`) the latest application with its status (`pending`, `approved`, `rejected`) and the staff reason (CPY-50), 404 when the member never applied; `getMyLeadPortfolio` (`GET /v1/copy/lead-portfolio/me`) the portfolio with its settings, 404 when the member is not a lead trader; `updateMyLeadPortfolio` (`PATCH /v1/copy/lead-portfolio/me`, a field left out stays) changes the profile and the CPY-3 settings. Approval creates the portfolio with the defaults of CPY-3 (staff decision, OXB-9.8). |
| CPY-6 | The requirements of CPY-1 are checked when the application is filed, not at approval: the account is at least 30 days old, the futures wallet holds at least `LEAD_MIN_BALANCE` (100 USDT, available plus locked) and the member has at least 10 closed futures trades (fills that realized profit or loss); otherwise 403 `LEAD_NOT_ELIGIBLE` with one detail per unmet requirement. A member with a portfolio gets 409 `LEAD_ALREADY`, one with a pending application 409 `LEAD_APPLICATION_PENDING`; a nickname already used by a portfolio or a pending application (unique, case-insensitive) 409 `LEAD_NICKNAME_TAKEN`. Invalid input → 422 `VALIDATION_FAILED`. |
| CPY-7 | Portfolio settings (CPY-3): `visibility` `public` or `private` (a private portfolio has a 16-hex `inviteCode`, made when it turns private and kept until it turns public), `maxCopiers` 1 to the staff cap (default 100; cap default and ceiling 1 000), `minCopyAmount` in minor units of USDT (an integer in a string, default 0), `profitShareBps` 0 to 2 000 (default 1 000), `allowedSymbols` at most 200 upper-case symbols, empty meaning all. A lower `maxCopiers` or a higher `minCopyAmount` applies to new follows only. |

## Copiers

| ID | Rule |
|---|---|
| CPY-10 | `followLeadTrader { portfolioId, amount, mode }` opens a **copy wallet**: an isolated futures sub-account of the copier funded by internal transfer from their futures wallet (LED-30). One copy wallet per (copier, portfolio); a copier follows at most 10 portfolios. |
| CPY-11 | Modes: **fixed amount** (each mirrored order uses a fixed margin set by the copier) or **fixed ratio** (size = lead size × copy-wallet equity / lead-portfolio equity at fill time). |
| CPY-12 | Leverage and margin: follow the lead's (default) or override with the copier's own leverage (capped by symbol tier, RSK-50); margin mode is isolated in the copy wallet. |
| CPY-13 | Copy controls: TP/SL percentages on each mirrored position, and a **max loss stop** on the copy wallet (equity drop ≥ X % from the amount invested); hitting it closes all copy positions and stops copying. |
| CPY-14 | `unfollowLeadTrader { portfolioId, closePositions }`: with `true` all copy positions close at market; with `false` they stay open in the copy wallet as the copier's own positions, no longer mirrored. The remaining funds return to the futures wallet after positions are closed, minus any profit share due (CPY-31). |
| CPY-15 | Operations of the copier (tag `copytrading`, member bearer): `followLeadTrader` (`POST /v1/copy/follows`, body `portfolioId`, `amount` in minor units of USDT as a digit string, `mode` `fixed_amount` or `fixed_ratio`, `fixedMargin` (minor units, required with `fixed_amount`, refused with `fixed_ratio`), `leverage` 0–125 (0 or left out follows the lead's, CPY-12), `takeProfitBps` 0–100 000, `stopLossBps` 0–10 000, `maxLossBps` 0–10 000 (0 or left out is off, CPY-13), `inviteCode` for a private portfolio) answers 201 with the copy wallet; `unfollowLeadTrader` (`POST /v1/copy/follows/{portfolioId}/unfollow`, body `closePositions`) answers 200 with the wallet; `updateMyCopyWallet` (`PATCH /v1/copy/follows/{portfolioId}`, fields as in follow except `amount`, `portfolioId` and `inviteCode`, a field left out stays, moving to `fixed_ratio` drops `fixedMargin`) answers 200, 409 `COPY_NOT_ACTIVE` when the wallet no longer copies; `listMyCopyWallets` (`GET /v1/copy/follows/me`, page `{ data, pageInfo }` on `first` / `after`, newest first, closed wallets as history). A copy wallet shows `id`, `portfolioId`, `portfolioNickname`, `status`, the controls, `invested`, `available` (funds no position holds) and its times. A control change applies to orders mirrored after it. |
| CPY-16 | A copy wallet's funds sit on the ledger system account `copy:<walletId>` of the futures wallet (CPY-10): follow is one `transfer` entry from the copier's available futures balance (short → 422 `INSUFFICIENT_FUNDS`, LED-6) keyed `copy-fund:<walletId>`, in the same transaction as the wallet row. Status: `active` (mirrored), `stopped` (the max loss stop hit, CPY-13), `unfollowing` (positions closing, funds still in), `detached` (unfollowed with positions kept as the copier's own), `closed` (funds returned). A wallet not `closed` is unique per (copier, portfolio); only `active` is mirrored. |
| CPY-17 | `followLeadTrader` refuses: 404 no such portfolio; 403 `COPY_OWN_PORTFOLIO` (a lead trader copying their own portfolio); 409 `COPY_PORTFOLIO_SUSPENDED` (CPY-50); 403 `COPY_INVITE_REQUIRED` (private portfolio, invite code missing or wrong, CPY-7); 409 `COPY_ALREADY_FOLLOWING`; 409 `COPY_FOLLOW_LIMIT` (the copier has 10 wallets not closed, CPY-10); 409 `COPY_PORTFOLIO_FULL` (wallets not closed reach `maxCopiers`, CPY-7); 422 `COPY_AMOUNT_TOO_LOW` (below `minCopyAmount`); 422 `VALIDATION_FAILED` for an amount ≤ 0 or controls out of range. The copier's checks run under the copier's lock and the portfolio row, so two follows never pass the same limit. |
| CPY-18 | Unfollow (CPY-14): mirroring stops at once. With `closePositions` true the copy positions close at market, with false they stay. When the wallet holds no position, its remaining funds return to the copier's futures wallet in one `transfer` entry keyed `copy-refund:<walletId>` (the profit share due, CPY-31, is taken first by the settlement of OXB-9.4) and the wallet is `closed`; otherwise it is `unfollowing` (true) or `detached` (false) and closes when its last position does. 404 when the copier has no wallet not closed on the portfolio. The max loss stop and the TP/SL percentages are enforced by the mirroring engine (CPY-20); a leverage override is capped by the symbol tier at mirroring (RSK-50). |

## Mirroring engine

| ID | Rule |
|---|---|
| CPY-20 | The `copier` service consumes the lead portfolio's fill and position events from the event log (EXC-21) and, per active copier, submits mirrored orders to matching through the normal order path (reduce-only for reductions, FUT-4). Opening and closing follow the lead's fills, not the lead's order placement. The engine runs as background tasks of the copytrading module (CPY-26..CPY-28). |
| CPY-21 | Sizing per CPY-11, rounded down to the symbol's lot (stepSize); a result below min notional is skipped and recorded `skipped_min_notional`; insufficient copy-wallet margin skips with `skipped_margin`. Mirrored orders are MARKET with a slippage cap (`COPY_MAX_SLIPPAGE_BPS`, default 50, per portfolio, CPY-74); a fill beyond it is cancelled and recorded. |
| CPY-22 | Idempotent per copier: the order id is derived from (lead fill id, copier id) and doubles as the idempotency key (LED-20, XAP-2), so a replay or retry never doubles a copy. |
| CPY-23 | Failure isolation: each copier is processed independently with a bounded per-copier queue; one copier's rejection, slow account or error never delays or blocks the others, and errors are recorded on that copy (visible to the copier). |
| CPY-24 | Latency: p99 lead fill → mirrored order accepted ≤ 200 ms for 1 000 copiers of one portfolio on reference hardware; a benchmark proves it (EXC-27). |
| CPY-25 | The mirroring engine is deterministic given the event stream and copier settings at each sequence (EXC-22), and shards by lead portfolio. |
| CPY-26 | Accounts and fills: a lead portfolio trades from its own futures account keyed by the portfolio id (CPY-2), a copy wallet from one keyed by the wallet id. The engine reads the portfolio account's fills in stream order per perp shard (`futures_trades` by shard, seq and event index, as projected from `evt.perp.<shard>`, FUT-13) after a cursor per (portfolio, shard), and keeps the lead's net position per symbol as those fills built it. A fill that adds to the lead position (or opens it) is an **opening** fill, one against it a **reducing** fill; a fill that crosses zero is both. A reducing fill shrinks each copy position on that side in the lead's proportion (rounded down to the lot) and closes it whole when the lead's closes; an opening fill is sized by CPY-11 at the copier's leverage, or the lead's when the copier follows it (CPY-12), capped by the symbol's max leverage. Only fills made after the wallet was created are copied; a fill of the account with itself is left out. |
| CPY-27 | Fan-out and copies: under the portfolio's lock (one process per portfolio at a time), each new lead fill writes one `pending` copy per active wallet, with the fill (`leadFillKey` `perp:<shard>:<seq>:<eventIndex>:<m\|t>`, side, size, price, the lead position before it, the lead account's futures balance and leverage, the portfolio's slippage cap, CPY-74) and the wallet's controls at that sequence, in the transaction that moves the cursor; a copy exists once per (wallet, lead fill). A symbol outside `allowedSymbols` is recorded `skipped_symbol`. Each wallet works its copies in fill order on its own task with a bounded wake queue; a copy that fails with a server error stays pending and is tried again (at most 5 times), then it is `failed`. Statuses: `pending`, `placed`, `skipped_min_notional`, `skipped_margin` (also when the lead's balance is not above zero), `skipped_symbol`, `slippage_canceled` (the IOC order filled less than asked), `failed` (with the error; also for a copy of a wallet that stopped copying, `COPY_NOT_ACTIVE`). |
| CPY-28 | Money of a copy: before an opening order, the margin and taker fee it holds at its limit price that the wallet's futures account lacks move from `copy:<walletId>` in one `transfer` entry keyed `copy-margin:<walletId>:<leadFillKey>:<amount>`, only when `copy:<walletId>` holds them (a ledger system account may go below zero, a copy wallet never does), else `skipped_margin`. The orders are IOC limits at `COPY_MAX_SLIPPAGE_BPS` from the lead's price, the reduction (reduce-only, key `copy:<leadFillKey>:r`) before the opening part (key `copy:<leadFillKey>:o`, with the TP/SL of CPY-13 attached: bps of the position margin, so the price moves by bps ÷ leverage), on the wallet's futures account through `placeFuturesOrder`. When the wallet's futures account holds no position and no live order, its free funds return to `copy:<walletId>`; a copy wallet's `available` is both. The max loss stop compares `copy:<walletId>` plus the futures balance and unrealized PnL at the marks with `invested`, after each copy and every 2 seconds: when hit the wallet is `stopped` (reason `max_loss`) and its positions close at market. An `unfollowing` or `detached` wallet with no position and no live order left closes through `unfollowLeadTrader` (CPY-18). |

## Lead portfolio desk

| ID | Rule |
|---|---|
| CPY-70 | Funding (CPY-2): the approved lead moves USDT between their futures wallet and the portfolio's futures account (keyed by the portfolio id, CPY-26) with `transferMyLeadPortfolioFunds` (`POST /v1/copy/lead-portfolio/me/transfers`, header `Idempotency-Key`, body `direction` `in` or `out` and `amount` in minor units as a digit string above 0): one balanced `transfer` entry between the two futures `available` accounts keyed `copy-lead:<portfolioId>:<key>` (LED-20), and one transfer record per (portfolio, key), in one transaction under the portfolio row (a follow waits on it, CPY-17). A short source is 422 `INSUFFICIENT_FUNDS` (LED-6); holds stay where they are, only `available` moves. A repeated key returns the first transfer; the key with another direction or amount is 409 `IDEMPOTENCY_CONFLICT`. `listMyLeadPortfolioTransfers` (`GET /v1/copy/lead-portfolio/me/transfers`, page on `first` / `after`, newest first) lists them. |
| CPY-71 | Withdrawal limit: a transfer `out` takes at most the account's `available` less any unrealized loss of its open positions at the marks, and, while the portfolio has copy wallets not closed, leaves its equity (`available + locked + unrealized`) at `LEAD_MIN_BALANCE` (100 USDT) or more, so ratio sizing (CPY-11) keeps a base; more is 422 `COPY_WITHDRAW_LIMIT`. Profit shares are paid to the lead's own futures wallet (CPY-31), so they are no claim on the portfolio. |
| CPY-72 | Trading: the lead trades the portfolio's account only through the portfolio operations, each the futures operation on that account (same filters, admission, margin holds, risk checks and problem codes, FUT-3..5, FUT-8, FUT-18, RSK-10): `placeMyLeadPortfolioOrder` (`POST /v1/copy/lead-portfolio/me/orders`, header `Idempotency-Key`, the body of `placeFuturesOrder`; 200 when answered, 202 to poll, XAP-5), `cancelMyLeadPortfolioOrder` (`DELETE /v1/copy/lead-portfolio/me/orders/{orderId}`), `cancelAllMyLeadPortfolioOrders` (`DELETE /v1/copy/lead-portfolio/me/orders`, optional `symbol`), `closeMyLeadPortfolioPosition` (`POST /v1/copy/lead-portfolio/me/positions/{symbol}/close`, header `Idempotency-Key`, optional `quantity`; a reduce-only `MARKET` order of the whole position or that part, 404 when flat) and `setMyLeadPortfolioLeverage` (`POST /v1/copy/lead-portfolio/me/leverage`, header `Idempotency-Key`, body `symbol`, `leverage`). The account's fills are the lead fills of CPY-26; the lead's personal futures account is never mirrored. |
| CPY-73 | Reads (lead only, member bearer): `getMyLeadPortfolioBalance` (`GET /v1/copy/lead-portfolio/me/balance`: `available`, `locked`, `unrealizedPnl`, `equity`, `withdrawable` per CPY-71, minor units as digit strings, and `openCopyWallets`), `listMyLeadPortfolioPositions` (`GET /v1/copy/lead-portfolio/me/positions`, `{ data }` by symbol), `listMyLeadPortfolioOpenOrders` (`GET /v1/copy/lead-portfolio/me/orders/open`) and `listMyLeadPortfolioOrderHistory` (`GET /v1/copy/lead-portfolio/me/orders`), pages on `first` / `after`, newest first, optional `symbol`. The public stats of CPY-4 are computed from this account (its ledger entries and fills), never from the lead's personal account. |
| CPY-74 | Slippage cap: `COPY_MAX_SLIPPAGE_BPS` is config (default 50, 1 to 1 000); a portfolio may set its own `maxSlippageBps` (1 to 1 000) through `updateMyLeadPortfolio`, 0 returning to the config's, shown on the portfolio (null when it follows the config). The cap in force when a fill is fanned out is written on each copy (CPY-27), so a copy worked later or again prices its IOC limits as at that sequence (CPY-25). |
| CPY-75 | Every portfolio operation answers 404 when the member has no lead portfolio. A suspended portfolio (CPY-50) keeps its desk for reducing only: transfers, cancels, closes, leverage and reduce-only, close-position, take-profit and stop-loss orders are allowed; an order that may open or add is 409 `COPY_PORTFOLIO_SUSPENDED`. A symbol outside `allowedSymbols` may be traded; its fills are recorded `skipped_symbol` for copiers (CPY-27). |

## Profit sharing

| ID | Rule |
|---|---|
| CPY-30 | The lead trader earns the portfolio's profit share rate × the copier's **realized net profit** (after fees and funding) above the copy wallet's **high-water mark**; no share on losses, and losses must be recovered before a new share is due. |
| CPY-31 | Settlement daily at 00:00 UTC and at unfollow: one ledger entry per (copier, portfolio, period) from the copy wallet to the lead trader's futures wallet, keyed `copy-share:<portfolioId>:<copierId>:<period>` (LED-20); the high-water mark moves up only after settlement. |
| CPY-32 | Property test: over random sequences of fills, funding and settlements, Σ shares paid ≤ rate × max(0, cumulative net profit), and the high-water mark never decreases. |

## Leaderboards and pages

| ID | Rule |
|---|---|
| CPY-40 | Leaderboard of public portfolios sortable by ROI, PnL, MDD, win rate, AUM and copiers per period; minimum 7 trading days to appear. |
| CPY-41 | Web: copy-trading home (leaderboard), lead trader page (stats, chart of equity, positions if shown), follow dialog (CPY-10..13), "my copies" (per copy wallet: PnL, positions, settings, history, unfollow), lead dashboard (copiers, earned shares). EN + VI (XUI-9). |

## Moderation

| ID | Rule |
|---|---|
| CPY-50 | Staff (`exchange.copy`) approve / reject applications, suspend a lead trader (copying stops: copiers keep positions as their own, CPY-14 `false`), hide a portfolio from the leaderboard, and edit caps; every action is in the audit log with a reason shown to the lead trader. |

## Parity notes

Matches the common convention of copy trading on futures: lead portfolios, fixed-amount and
fixed-ratio copy, per-copy isolated wallets, TP/SL and stop on the copy, profit share on net profit
with a high-water mark, leaderboards with ROI / PnL / MDD / win rate / AUM.

## Later

| ID | Rule |
|---|---|
| CPY-60 | Spot copy trading: same model on spot fills with a spot copy wallet; separate plan after futures copy is stable. |
