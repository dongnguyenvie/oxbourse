---
title: Copy trading
description: Lead traders, copiers, the order mirroring engine, profit sharing, leaderboards and staff moderation; futures first.
order: 43
prefixes: [CPY]
covers: 'Lead trader application and profile, public stats, copier modes and copy wallets, risk controls, order mirroring, profit share with high-water mark, leaderboards, admin moderation'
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
| CPY-8 | Job `copytrading.compute-stats` (schedule `copytrading-compute-stats`, cron `*/5 * * * *` UTC, no payload) recomputes the CPY-4 stats of every lead portfolio and is idempotent. Per portfolio it records today's equity (the lead's futures USDT wallet, available plus locked, last run of the UTC day wins) in `copy_lead_equity_daily`, then writes one `copy_lead_stats` row per period (`7d`, `30d`, `90d`, `all`). A period holds the last N UTC days up to today. PnL = Σ (realized PnL − fee) of the lead's futures fills in it; ROI = PnL / equity at the end of the day before the period (the first recorded equity when younger), in basis points, 0 without an equity; MDD = the largest peak-to-trough fall of the daily equity of the period, in basis points; win rate = closing fills (realized PnL ≠ 0) with realized PnL − fee > 0 over closing fills, in basis points; trading days = UTC days with a fill; AUM and copier count come from the copy book (OXB-9.2), 0 until it exists. One portfolio failing is logged and does not stop the others; the job then fails and retries. |

## Copiers

| ID | Rule |
|---|---|
| CPY-10 | `followLeadTrader { portfolioId, amount, mode }` opens a **copy wallet**: an isolated futures sub-account of the copier funded by internal transfer from their futures wallet (LED-30). One copy wallet per (copier, portfolio); a copier follows at most 10 portfolios. |
| CPY-11 | Modes: **fixed amount** (each mirrored order uses a fixed margin set by the copier) or **fixed ratio** (size = lead size × copy-wallet equity / lead-portfolio equity at fill time). |
| CPY-12 | Leverage and margin: follow the lead's (default) or override with the copier's own leverage (capped by symbol tier, RSK-50); margin mode is isolated in the copy wallet. |
| CPY-13 | Copy controls: TP/SL percentages on each mirrored position, and a **max loss stop** on the copy wallet (equity drop ≥ X % from the amount invested); hitting it closes all copy positions and stops copying. |
| CPY-14 | `unfollowLeadTrader { portfolioId, closePositions }`: with `true` all copy positions close at market; with `false` they stay open in the copy wallet as the copier's own positions, no longer mirrored. The remaining funds return to the futures wallet after positions are closed, minus any profit share due (CPY-31). |

## Mirroring engine

| ID | Rule |
|---|---|
| CPY-20 | The `copier` service consumes the lead portfolio's fill and position events from the event log (EXC-21) and, per active copier, submits mirrored orders to matching through the normal order path (reduce-only for reductions, FUT-4). Opening and closing follow the lead's fills, not the lead's order placement. |
| CPY-21 | Sizing per CPY-11, rounded down to the symbol's lot (stepSize); a result below min notional is skipped and recorded `skipped_min_notional`; insufficient copy-wallet margin skips with `skipped_margin`. Mirrored orders are MARKET with a slippage cap (`COPY_MAX_SLIPPAGE_BPS`, default 50); a fill beyond it is cancelled and recorded. |
| CPY-22 | Idempotent per copier: the order id is derived from (lead fill id, copier id) and doubles as the idempotency key (LED-20, XAP-2), so a replay or retry never doubles a copy. |
| CPY-23 | Failure isolation: each copier is processed independently with a bounded per-copier queue; one copier's rejection, slow account or error never delays or blocks the others, and errors are recorded on that copy (visible to the copier). |
| CPY-24 | Latency: p99 lead fill → mirrored order accepted ≤ 200 ms for 1 000 copiers of one portfolio on reference hardware; a benchmark proves it (EXC-27). |
| CPY-25 | The mirroring engine is deterministic given the event stream and copier settings at each sequence (EXC-22), and shards by lead portfolio. |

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
| CPY-42 | `listLeaderboard` (`GET /v1/copy/leaderboard`, tag `copytrading`, member bearer): a page `{ data, pageInfo }` on `first` / `after` of public portfolios (active, not hidden by staff, visibility `public`, at least 7 trading days, CPY-40) with the stats of `period` (`7d`, `30d`, `90d`, `all`, default `30d`) ordered by `sort` (`roi` default, `pnl`, `mdd`, `winRate`, `aum`, `copiers`): a lower `mdd` ranks first, any other stat higher first, ties by portfolio id. An entry has `portfolioId`, `nickname`, `avatarFileId`, `profitShareBps`, `roiBps`, `pnl` and `aum` (integers in strings, minor units), `mddBps`, `winRateBps`, `copiers`, `tradingDays`, `computedAt`. A wrong `period`, `sort` or `first` → 422 `VALIDATION_FAILED`, a bad `after` → 400 `INVALID_CURSOR`. |
| CPY-43 | `getLeadTrader` (`GET /v1/copy/lead-traders/{portfolioId}`, member bearer): the profile (nickname, bio, avatar, profit share, max copiers, min copy amount, status), trading days, AUM, copier count, `computedAt` (null before the first run), `stats` (one entry per computed period) and `equity`, the daily equity of the last 90 days oldest first, for the chart of CPY-41. 404 when the portfolio does not exist or is private or hidden by staff (CPY-50) and the caller is not its owner. Copiers' identities are never in it (CPY-4). |
| CPY-41 | Web: copy-trading home (leaderboard), lead trader page (stats, chart of equity, positions if shown), follow dialog (CPY-10..13), "my copies" (per copy wallet: PnL, positions, settings, history, unfollow), lead dashboard (copiers, earned shares). EN + VI (XUI-9). |

## Moderation

| ID | Rule |
|---|---|
| CPY-50 | Staff (`exchange.copy`) approve / reject applications, suspend a lead trader (copying stops: copiers keep positions as their own, CPY-14 `false`), hide a portfolio from the leaderboard, and edit caps; every action is in the audit log with a reason shown to the lead trader. |
| CPY-51 | Operations of staff (tag `admin-copytrading`, `/v1/admin/copytrading`, permission `exchange:copy_write`, admin role): `adminLeadApplications` and `adminLeadPortfolios` (`GET`, filter `status`, pages `{ data, pageInfo }`); `adminApproveLeadApplication` and `adminRejectLeadApplication` (`POST .../lead-applications/{id}/approve` and `/reject`); `adminSuspendLeadPortfolio` and `adminRestoreLeadPortfolio` (`POST .../lead-portfolios/{id}/suspend` and `/restore`); `adminSetLeadPortfolioHidden` (`POST .../hidden`, `hidden` true or false); `adminSetLeadPortfolioCaps` (`PATCH .../caps`, `staffMaxCopiers` 1 to 1 000, `maxCopiers` is lowered to it when above). Every write takes a `reason` of 1 to 500 characters after trimming (optional on approval), 422 `VALIDATION_FAILED` otherwise. |
| CPY-52 | Approval creates the portfolio with the CPY-3 defaults in one transaction with the audit row (the portfolio belongs to the applicant, a nickname or member already in use answers 409 `LEAD_NICKNAME_TAKEN` or `LEAD_ALREADY`); an application that is not pending answers 409 `LEAD_APPLICATION_DECIDED`. A rejection stores the reason on the application (CPY-5 `getMyLeadApplication` shows it). Suspending sets the portfolio `suspended` and keeps the reason in `moderationReason` of the staff list; hiding only removes it from the leaderboard (CPY-40) and does not touch copiers. Each action writes one audit row (`copy.lead_application.approve`, `.reject`, `copy.lead_portfolio.suspend`, `.restore`, `.hide`, `.show`, `.caps`) with the state before and after and the reason, and an unauthorised call writes `permission_denied` (ADM-2). |
| CPY-53 | Web console `/admin/copy-trading` (permission `exchange:copy_write`): an applications tab (filter by status, approve with an optional note, reject with a reason) and a lead portfolios tab (suspend, restore, hide, show, edit the cap, each with a reason dialog); EN and VI (XUI-9). |

## Parity notes

Matches the common convention of copy trading on futures: lead portfolios, fixed-amount and
fixed-ratio copy, per-copy isolated wallets, TP/SL and stop on the copy, profit share on net profit
with a high-water mark, leaderboards with ROI / PnL / MDD / win rate / AUM.

## Later

| ID | Rule |
|---|---|
| CPY-60 | Spot copy trading: same model on spot fills with a spot copy wallet; separate plan after futures copy is stable. |
