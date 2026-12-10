---
title: OXB-15.44 Mobile UI/UX audit and fixes
id: OXB-15.44
kind: phase
plan: OXB-15
status: done
area: web
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-44
blocked_by: [OXB-15.42]
specs: [XUI-30, WSH-32, XUI-3, XUI-6, XUI-7]
created: 2026-12-10
updated: "2026-12-10"
order: 44
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-15.44 Mobile UI/UX audit and fixes

Plan: [OXB-15](./plan)

## Goal

Every member screen fits a 375 / 390 px phone in EN and VI, dark and light: no sideways scroll,
amounts at their asset's display decimals, wide lists as cards, a five-cell tab bar.

## Spec

XUI-30 (new), WSH-32 (five-cell tab bar and More), XUI-3, XUI-6, XUI-7.

## Files owned

- Create: `apps/web/app/shared/utils/format-amount.ts`, `apps/web/tests/mobile-layout.test.mjs`,
  `mockups/oxbourse/screenshots-oxb-15-44/`.
- Modify: `apps/web/app/shell/app-tab-bar.vue`, `apps/web/app/core/navigation/{routes,nav-icons}.ts`,
  the wallet view, balances, withdrawals, transfer and withdraw dialogs and `use-wallet`, the faucet
  dialog and rules, the binary order list, order form, round history and `binary-format`, the
  futures positions table, open orders and order form, the spot order tabs, order form and view,
  `market-row.vue`, `market-stats-24h.vue`, EN / VI locales, `trading-web.md`, `web-shell.md`.

## Steps

1. Ran the stack locally (`oxb_bin_single --mm-bot`, replay feed, faucet on), a funded member with
   spot, futures and binary orders, and drove the old and new web side by side in Chrome at 375 /
   390 px.
2. XUI-30 in the spec; amount helpers and their tests; then the screens below.

## Audit: found and fixed, per screen

- **Tab bar**: 7 items, "Copy trading" on two lines → Home, Trade, Futures, Wallet, More; More is a
  bottom sheet with Binary, Copy trading, Settings, Support, language and colour mode (phones had
  no language or theme switch outside Settings). Binary has its own icon (was Trade's) and stays
  active on any symbol.
- **Wallet**: page scrolled sideways (441 / 390 px), "In orders" cut off → card rows below `sm`
  (available, with "In orders" under it only when non-zero); ETH read `0.500000000000000000` →
  display decimals (USDT 2, BTC / ETH 6), cut toward zero, grouped; the four actions wrapped
  beside the title → one row of icon cells under it; new estimated total in USDT at the last spot
  price (partial note when an asset has no price); withdrawals list as cards; transfer, withdraw
  and faucet dialogs show the same formatting (faucet limits were `1000.000000 USDT`).
- **Binary**: "My stakes" pushed the page to 496 px, market name on three lines, "Open → close"
  wrapping → cards below `sm`, table cells `nowrap` above; an open stake read `– → –` → "Waiting
  for the round to lock" / "<open> → at close"; index prices mixed 1 and 2 decimals → always 2;
  round history aligned in columns; stake presets and Up / Down are full touch targets.
- **Futures**: positions table needed a sideways scroll → a card per position with all figures
  and full-size Margin / Close buttons; open orders as cards; available and margin estimate read
  6 decimals → display decimals; header last price grouped.
- **Spot**: open orders, order history and trades as cards with a full-size Cancel; the tab list
  scrolls inside its card; available balance and the balances tab at display decimals; header
  and 24h figures grouped (also on futures).
- **Home**: market overview prices grouped.
- Checked with no change needed: sign-in, OTP, consent, onboarding, copy trading (leaderboard, my
  copies, lead desk), settings, settings / data, public home, support (no overflow at 375 in EN /
  VI, dark / light).

## Acceptance

- [x] No member screen scrolls sideways at 375 or 390 px (measured on every screen above).
- [x] Wallet and binary lists are cards on a phone; amounts at display decimals.
- [x] Tab bar of five cells, More sheet, EN and VI.
- [x] Before / after screenshots in `mockups/oxbourse/screenshots-oxb-15-44/`.

## Gates

- [x] `pnpm gates:web`, `pnpm check:api:web`, `pnpm --filter web test`, `pnpm lint:spec`, `pnpm check:docs`.

## Notes

Left for later: the spot "Time in force" select clips "Good till cancelled" at 375 px; the chart's
price axis can overlap two labels; the binary screen opens on the paper book with a duplicated
"Paper" badge beside the Live / Paper switch; a shared responsive list component could replace the
per-list card markup.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: mobile audit: tab bar, wallet, binary, futures, spot
