# Oxbourse UI mockups

`oxbourse-ui.html`: one interactive page with a screen switcher (`#markets`, `#spot`, `#futures`,
`#binary`, `#wallet`, `#copy`, `#admin`, `#signin`), sample data only. Open it in a browser.
Artifact: https://claude.ai/artifact/9CLYtGXF9Mg8Xf57nCMe5U (private to the owner).

Design reference only; tokens become `apps/web/app/assets/css/main.css` semantic tokens (ENG-140).

## Tokens

| Token | Dark | Light | Use |
|---|---|---|---|
| `bg` | `#0a0d12` | `#eef0f3` | page ground behind panels |
| `panel` / `panel-2` | `#10141b` / `#161b24` | `#ffffff` / `#f6f7f9` | panels / inputs, nested cards |
| `line` / `line-2` | `#212835` / `#2b3444` | `#e3e6eb` / `#d5dae1` | rules / control borders |
| `ink` / `ink-2` / `muted` | `#e7ebf1` / `#a3adbb` / `#6f7a8b` | `#121620` / `#4a5363` / `#7a8494` | text levels |
| `ox` (brand, primary) | `#8f74ff` | `#6a4ff0` | primary buttons, active tab, focus ring (continues the stack's plum) |
| `up` / `down` | `#1fbf86` / `#f2495e` | `#0f9d6c` / `#d9314a` | price direction, buy/sell, PnL |
| `up` / `down` colour-blind | `#3b8cff` / `#ff9419` | same | member setting; always paired with sign or ▲▼ |
| `warn` / `info` | `#f3b13c` / `#4aa3ff` | | liquidation price, risk flags |

Up/down never carry meaning by colour alone: signs, ▲/▼ and labels go with them.

## Type

Inter 400/500/600/700 for UI; JetBrains Mono with tabular numbers for every price, size, balance,
time and id (`.n`). Base 13px (trading density); 12px tables and labels; 14px inputs; 16–18px
ticker price; 22px stats; 28px page titles.

## Layout

- 4px spacing grid; panels radius 10px, controls 6px; 1px rules, no shadows.
- Header 48px; ticker strip; trade grid `[chart 1fr | book 288px | order form 304px]`, positions
  and orders tabs under the chart. 1100px: book and form share a row under the chart. Under 760px:
  one column, sticky buy/sell bar at the bottom.
- Order book rows 20px with depth bars; controls 32–36px (admin 28–30px, `.theme-admin`); primary
  trade buttons 40px.
- Wallet and admin: left section nav 200–220px, content column (horizontal tabs on phones).
- Tables scroll sideways in their own wrapper; secondary columns hide on phones.

## Wallet and token management

`oxbourse-wallet-admin.html`: one interactive page with a section nav (`#assets`, `#wallets`,
`#deposits`, `#sweeps`, `#withdrawals`, `#recon`, `#signer`, `#faucet`, `#wallet`), Sepolia sample data only,
fake `0xAbC…` placeholders, no key material. Same tokens, type and EN/VI switch as above.
Artifact: https://claude.ai/artifact/PiZu7iax8uvtXWDamEUYHh (private to the owner).

- Admin: assets & tokens (WAL-2, WAL-8; per-network edit with audited reason), hot / cold wallets
  (HOT_WALLET_MAX gauge, cold address read-only, nonce allocator), deposit addresses and deposits
  (HD path, confirmations, reorged / credited / swept), sweeps (gas top-up, signed tx before
  broadcast, retry), withdrawals queue (four-eyes, step-up, risk flags, explorer link), chain
  reconciliation (drift vs RECON_TOLERANCE), signer status (mock / remote, WAL-30..32).
- Member: wallet balances across funding / spot / futures / binary, transfer, deposit, withdraw
  with whitelist and OTP, whitelist management, history.
- Marked "proposed": per-network `sweep_min` / `hot_wallet_max` (config values in WAL-23/24 today)
  and signer latency.
- Demo faucet (OXB-11): app-wide "Demo mode: test funds" banner, member Top up (demo) dialog with
  per-request and daily caps, withdraw disabled while demo mode is on, faucet rows labelled in
  history; admin `#faucet` page with issued totals, pause switch, grant with reason and audit list.
