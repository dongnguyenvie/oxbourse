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
| PAP-12 | The bot is configured by `MM_*` variables (`MM_ENABLED`, `MM_MEMBER_ID`, `MM_SYMBOLS`, `MM_SPREAD_BPS`, `MM_LEVEL_STEP_BPS`, `MM_LEVELS`, `MM_SIZE`, `MM_MAX_INVENTORY`, `MM_SKEW_BPS`, `MM_REFRESH_MS`, `MM_REQUOTE_BPS`, `MM_MAX_AGE_MS`, `MM_MAX_ORDERS_PER_SEC`, `MM_INDEX_STALE_MS`, `MM_KILL_FILE`). It is off unless `MM_ENABLED=true` and refuses `APP_ENV=production` unless `MM_ALLOW_PRODUCTION=true` too. It places post-only limit orders through the spot gateway as the `MM_MEMBER_ID` member, replaces the whole ladder when the index moves `MM_REQUOTE_BPS` or the ladder is `MM_MAX_AGE_MS` old, skews the quoted mid against its net position, and cancels everything while `MM_KILL_FILE` exists (the kill switch of XAD-22), the index is missing or older than `MM_INDEX_STALE_MS`, or the index is degraded. The member is funded by a dev seed, never by the bot: `oxb_bin_cli seed` with `MM_MEMBER_ID` set (an id, no key or secret) posts, per asset (1,000,000 USDT, 10 BTC, 100 ETH), one balanced `transfer` entry keyed `seed:mm-funds:<asset>` that debits the system account `mm` and credits the member's spot `available` account on the real book (LED-2, LED-3, LED-12); a second run posts nothing, and without `MM_MEMBER_ID` the seed skips it. |
