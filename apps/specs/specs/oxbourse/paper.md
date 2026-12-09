---
title: Paper trading and market maker
description: Paper mode with play balances on the same engines, and a market-maker bot that seeds liquidity.
order: 37
prefixes: [PAP]
covers: 'Paper book and faucet, switching modes, market-maker bot quoting around the index, bot limits'
---

# Paper trading and market maker

| ID | Rule |
|---|---|
| PAP-1 | Every member has a **paper** book (LED-1) with a faucet: `claimPaperFunds` credits 10 000 USDT (paper) at most once per 24 h, and `resetPaperAccount` returns it to the faucet amount. |
| PAP-2 | Paper orders run on separate engine shards and symbols of the same code (`*-PAPER` instances), so paper flow never touches real books or balances (EXC-5). |
| PAP-3 | The web app shows the active mode in the header on every trading screen; switching mode is explicit and never automatic. |
| PAP-4 | A demo deploy (`DEMO_MODE=true`) runs paper only: deposits and withdrawals are hidden and the real book is disabled. |
| PAP-5 | The paper book holds one asset, USDT. `claimPaperFunds` (`POST /v1/paper/claim`) credits the faucet amount to the member's paper `funding` wallet (kind `deposit`), balanced against the `paper_faucet` system account (book `paper`, LED-1; it may go negative, LED-6), and a second claim inside 24 h of the last one is refused with `RATE_LIMITED` (429, `Retry-After`). The cooldown row and the entry commit in one transaction, and the entry key is `paper:claim:<member>:<n>` (LED-20), so a retry never credits twice. `paperAccount` (`GET /v1/paper/account`) returns the paper wallets (available and locked, minor units as strings), the faucet amount and `nextClaimAt` (null when a claim is allowed). |
| PAP-6 | `resetPaperAccount` (`POST /v1/paper/reset`) returns the paper book to the faucet amount in one `adjustment` entry (key `paper:reset:<member>:<n>`): the `funding` wallet's available balance becomes the faucet amount, every other paper wallet of USDT becomes zero, and the offset goes to `paper_faucet`. It leaves the claim cooldown as it is and is refused with `OPERATION_IN_PROGRESS` (409) while any paper balance is locked (an open order) or a paper binary stake is `open` (BIN-10: it sits in `binary_pool`, not in a locked balance), so no hold loses its funds; the stake check runs in the reset transaction after the balance rows are locked, so a stake placed meanwhile cannot slip through. The member's paper balance rows lock `FOR UPDATE` while the reset reads them (LED-21). |
| PAP-7 | **Binary on the paper book**: binary stakes and payouts (BIN) run on the same code with the member's `binary` wallet in the book of the active mode (EXC-5, PAP-3); a paper order is posted to the `paper` book only, and its pool counterpart is the paper `binary_pool`, so paper flow never reaches a real account. Paper funds reach the `binary` wallet by `createTransfer` (LED-30) from the `funding` wallet, as real funds do. |
| PAP-10 | Service `mm-bot` quotes each enabled spot and perp symbol (real or paper, per config) with N levels around the index (spread, size, skew by inventory), refreshing on index change via the normal trading API with an API key of a `system:mm` member. |
| PAP-11 | The bot has hard limits: max inventory per asset, max order rate, kill switch from the admin console (XAD-22); it never self-trades (SPT-5) and stops quoting when the index is degraded (MKD-2). |
