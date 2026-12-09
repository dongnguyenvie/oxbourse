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
| PAP-10 | Service `mm-bot` quotes each enabled spot and perp symbol (real or paper, per config) with N levels around the index (spread, size, skew by inventory), refreshing on index change via the normal trading API with an API key of a `system:mm` member. |
| PAP-11 | The bot has hard limits: max inventory per asset, max order rate, kill switch from the admin console (XAD-22); it never self-trades (SPT-5) and stops quoting when the index is degraded (MKD-2). |
