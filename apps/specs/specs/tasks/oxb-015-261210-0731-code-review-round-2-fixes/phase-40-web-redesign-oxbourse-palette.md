---
title: "OXB-15.40 Web redesign: oxbourse palette, Home, Sign-in and Trade"
id: OXB-15.40
kind: phase
plan: OXB-15
status: done
area: web
model: opus
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-15-redesign
blocked_by: []
specs: [XUI-10, XUI-27, APP-3a, ENG-140, ENG-141, ENG-142, ENG-145, ENG-146]
created: 2026-12-10
updated: "2026-12-10"
order: 40
started: "2026-12-10"
finished: "2026-12-10"
minutes: 130
---

# OXB-15.40 Web redesign: oxbourse palette, Home, Sign-in and Trade

Plan: [OXB-15](./plan)

## Goal

The web app wears the oxbourse palette (dark first, near-black surfaces, one gold accent with dark
text on it, green up / red down, a matching light theme, Inter with tabular figures, 4–8px radii);
the public Home, the Sign-in page and the spot Trade screen follow the OXB-15.40 mockup canvas, and
no trade panel is ever blank. A visual change: components and API calls stay.

## Spec

web-shell *Design tokens*, *Base components*, *Home*, *Sign-in card*; XUI-10 (spot screen: full
width, market picker with last price and 24h change, mobile tabs, panel states), XUI-27 (member
home market overview), APP-3a (dark by default), ENG-140..142, ENG-145, ENG-146.

## Files owned

- Create: `apps/web/app/features/spot-trade/{market-display.ts,components/market-row.vue,components/market-overview.vue,components/market-tape.vue,components/market-picker.vue}`
- Modify: `apps/web/app/assets/css/main.css`, `apps/web/nuxt.config.ts`, `apps/web/package.json`,
  `pnpm-lock.yaml`, `apps/web/app/shared/ui/{button,badge,chip,card,pin-input,tabs,skeleton}`,
  `apps/web/app/shared/components/*` (logo, mark, empty and load states), the layouts and shell,
  `apps/web/app/views/{index,sign-in/index,app/home,app/trade/spot/[symbol],app/trade/futures/[symbol]}`,
  `apps/web/app/features/{auth,chart,spot-market,spot-trade,futures-trade,faucet}` components,
  the trade pages' meta, EN / VI locales, `web-shell.md`, `trading-web.md`, `app-settings.md`,
  `engineering.md` (ENG-142 wording), `docs/design-guidelines.md`.

## Steps

1. Mockup canvas first (Home, Sign-in email and code steps, spot Trade, palette and panel states;
   desktop and mobile; dark and light), sent to the coordinator before coding.
2. Tokens: replace the old palette in `main.css`; gold `primary` / `primary-hover`, `link` for text
   in the accent hue, `up` / `down`, `num`; radius 0.5rem; 44px controls; Inter; dark by default.
3. Base components (Button `buy` / `sell`, Badge tone `accent`, Chip, Card, PinInput, TabsList).
4. Home (hero, market overview, ticker strip, products, call to action), Sign-in (side pitch, email
   autofocus, paste hint), spot Trade (full width, market picker, mobile tabs, chart / book / trades
   loading, empty and error states), futures market selector never blank.

## Acceptance

- [x] No `plum` / gradient brand / Fraunces / Plus Jakarta left in `apps/web`.
- [x] The spot chart fills its column and shows an empty state on a market without trades.
- [x] Mobile spot screen: Chart / Order book / Trades tabs, sticky Buy / Sell bar above the tab bar.
- [x] Screenshots of Home, Sign-in and Trade, desktop and mobile, dark and light.

## Gates

- [x] `pnpm gates:web`, `pnpm check:api:web`, `pnpm --filter web test`, `pnpm lint:spec`,
  `pnpm check:docs`.

## Notes

Follow-ups (not in this phase): public 24h stats for the Home overview without a session (the
web realtime client connects only with a token, though the server accepts anonymous sockets for
public streams; `listSpotMarkets` has no 24h change); a futures market picker with price and
change like spot's; 24h high / low / volume in the trade header (no field in the contract); the
email templates still carry the old palette and name (`packages/email`); admin console pages
beyond sign-in not screenshotted (the TOTP sign-in needs a seeded admin).

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: palette, Home, Sign-in, Trade; mockup canvas
