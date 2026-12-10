---
title: Web shell
description: Route map, layouts, access rules, language handling and design tokens of apps/web.
order: 50
prefixes: [WSH]
covers: '`apps/web` route map, access rules, layouts, EN/VI, design tokens and base components'
---

# Web shell

`apps/web` (Nuxt 3, SPA) serves three areas: the **public pages**, the **web
version of the member app** and the **admin console**. Product rules for the web
are in [Web](/specs/oxbourse/web) and [Admin](/specs/oxbourse/admin); this
file records how the shell implements them. Phase: 🟢 MVP.

## Routes

| Area | Path | Layout | Access |
|---|---|---|---|
| Public | `/` (landing) | `default` | anyone |
| Public | `/terms`, `/privacy`, `/community-guidelines` | `default` | anyone |
| Public | `/support` | `default` | anyone |
| Auth | `/sign-in` | `auth` | signed out (a session is sent on to its home) |
| Auth | `/sign-in/consent` | `auth` | session with `needsConsent` (ACC-27) |
| Onboarding | `/onboarding` | `auth` | session in status `ONBOARDING` |
| App | `/app` → redirects to `/app/home` | — | session |
| App | `/app/home`, `/app/settings` | `app` | session |
| Admin | `/admin/sign-in` | none (own card) | signed-out admin (a session is sent on to `/admin`) |
| Admin | `/admin`, `/admin/users`, `/admin/users/[id]`, `/admin/audit`, `/admin/support`, `/admin/config`, `/admin/admins`, `/admin/account` | `admin` | admin session with the screen's permission ([Admin](/specs/oxbourse/admin#screens)) |

| ID | Rule |
|---|---|
| WSH-1 | Routes are the table above. Paths live in `apps/web/app/core/navigation/routes.ts`; nothing else hard-codes them. |

## Access rules

Member routes: `middleware/member-auth.global.ts`, reading `useSession()` state
after the API plugin restored the session.

| ID | Rule |
|---|---|
| WSH-10 | `/app/*` without a session → `/sign-in?redirect=<path>`; after sign-in the member lands on `<path>` (WEB-14). Only `/app` paths are honoured as `redirect`, anything else falls back to `/app/home`. |
| WSH-11 | A session with `needsConsent` → `/sign-in/consent` from every member route. |
| WSH-12 | A session in status `ONBOARDING` → `/onboarding` from `/app/*`; a member who finished onboarding is sent from `/onboarding` to `/app/home`. |
| WSH-13 | `/sign-in` with a session → the next step above, else `/app/home`. |
| WSH-14 | The member guard redirects in dev too. |

Admin routes: `middleware/admin-auth.global.ts` (admin session store). The admin
session is separate from the member one (ADM-1): its refresh token lives in its
own httpOnly cookie (`hf_admin_refresh`, path `/api/admin-session`), set and read
only by the `server/api/admin-session/*` routes; the access token stays in memory.
A reload restores it through that cookie.

| ID | Rule |
|---|---|
| WSH-15 | `/admin/*` without an admin session → `/admin/sign-in?redirect=<path>`; after sign-in the admin lands on `<path>` (only `/admin` paths are honoured). A member session gives no access. |
| WSH-16 | An admin with `mustChangePassword` → `/admin/account` from every admin route until the password is changed. |
| WSH-17 | A screen whose permission the admin lacks → `/admin`. Sub-routes inherit their section's permission (`/admin/users/:id` needs `user:read`). |
| WSH-18 | `/admin/sign-in` with a session → `/admin`. |
| WSH-19 | An expired admin session (refresh fails) sends the admin to `/admin/sign-in`. |
| WSH-20 | The guard redirects in dev too. |

## Layouts

| ID | Rule |
|---|---|
| WSH-30 | **default** — public header (logo, nav, language switcher, Sign in) and footer with the legal and support links. |
| WSH-31 | **auth** — logo and language switcher over a centered card. |
| WSH-32 | **app** — a bottom tab bar below `md` of five cells at most, four screens and `More` (a sheet with the other screens, support, language and colour mode; XUI-30); from `md` up every screen is in a left rail and there is no tab bar. On a phone the page ends with room for the tab bar and the iOS safe-area inset (`viewport-fit=cover`), so nothing sits under the bar. |
| WSH-33 | **admin** — collapsible sidebar with the screens the admin's permissions allow (from `adminMe`), and a header with language switcher, colour mode and the profile menu (email, role, Account, Sign out). |
| WSH-34 | One page container (`page-container`): the full width of its parent, 16 px side gutters (32 px from `md`), at most 1600 px, centred. The app and admin layouts wrap every page in it and the public pages, header and footer use it, so the content width never changes between pages; no page sets a narrower width of its own (prose and forms inside it may keep a reading width; the centred sign-in cards are the exception). Wide screens use more columns: wallet balances, settings, copy-trading lists. |
| WSH-35 | No page transition: the old page stays until the next one renders. A page or data panel that is loading shows a skeleton as wide as its content, never a blank or an empty table. |

## Language

| ID | Rule |
|---|---|
| WSH-40 | English and Vietnamese, default English. Messages in `apps/web/i18n/locales/{en,vi}.json`; both files carry the same keys. Key naming, plurals and the bare-text rule: engineering ENG-84..88 (`pnpm check:i18n`). |
| WSH-41 | No browser detection (APP-2): the first visit is English. The language switcher stores the choice in the `hf_locale` cookie, re-applied on load. |
| WSH-42 | Public pages: `/` is English, `/vi/...` Vietnamese (`prefix_except_default`); the member app, admin and sign-in are unprefixed (WEB-12a). The public pages are server-rendered via route rules (the rest stays SPA, WEB-10). |
| WSH-43 | No UI string is hard-coded in components, units and alt text included. The one exception is the dev-only `/design-system` gallery, whose sample copy is fixture data (it 404s in production builds). |

## Design tokens

The oxbourse palette: dark first, a near-black canvas, one gold accent with dark text on it, green
for buy / up and red for sell / down, defined once in `apps/web/app/assets/css/main.css`. Reference:
the OXB-15.40 mockup canvas (Home, Sign-in, spot Trade, both themes, desktop and mobile). The
colour mode defaults to dark (APP-3a).

| Token | Light | Dark | Use |
|---|---|---|---|
| `background` | `#FFFFFF` | `#0B0E11` | page |
| `popover` | `#FFFFFF` | `#181A20` | headers, the rail, menus, bands |
| `card` | `#FFFFFF` | `#1E2329` | panels and cards |
| `secondary` / `muted` / `accent` | `#F5F5F5` | `#2B3139` | surface 2, inputs on dark, hover and selected rows |
| `border` / `input` | `#EAECEF` | `#2B3139` | hairlines, 1px input borders |
| `foreground` | `#1E2329` | `#EAECEF` | body text |
| `soft-foreground` | `#474D57` | `#B7BDC6` | secondary copy |
| `muted-foreground` | `#5E6673` | `#848E9C` | hints, captions, column heads (AA on its surface) |
| `primary` / `primary-hover` | `#F0B90B` / `#FCD535` | same | the accent fill: the one primary action (`bg-brand`), selected tabs; text on it is `primary-foreground` `#181A20` |
| `link` | `#8C6500` | `#F0B90B` | text and icons in the accent hue (links, the active nav item) |
| `ring` | `#F0B90B` | same | 2px focus ring on every control |
| `up` / `success` | `#02865A` | `#0ECB81` | buy, price up, positive P&L |
| `down` / `destructive` | `#CF304A` | `#F6465D` | sell, price down, errors |
| `warning` / `info` | `#A35A00` / `#1D5FD1` | `#FFB547` / `#6EA8FE` | status |
| `ink` | `#181A20` | `#FFFFFF` | store buttons, Apple sign-in |
| `logo-tile` / `logo-mark` | `#F0B90B` / `#0B0E11` | `#0B0E11` / `#F0B90B` | the logo (WSH-50) |
| `sidebar*` | `#181A20` rail, gold selection | same | admin sidebar |
| `spotify` / `facebook` | `#1DB954` / `#1877F2` | same | provider buttons |
| `bg-image-scrim` | transparent → `rgb(11 14 17 / 85%)` | same | scrim under text on image tiles |

Numbers (prices, sizes, balances, timers) use the `num` utility: tabular figures, no wrap. A price
or change that has a direction takes `text-up` / `text-down`; the colour-blind switch of the book
and trades swaps them for `info` / `warning`.

Font sizes are Tailwind's steps plus `text-4xs` 9px, `text-3xs` 10px,
`text-2xs` 11px, `text-13`, `text-15` (member body copy and inputs), `text-26`
(card and page titles) and `text-28` (profile name, large counters); rules in
engineering.md ENG-140..142.

Radius 0.5rem in the member scope, 0.375rem in the admin console; dense and sharp, no pills except
avatars and status dots. One mapping for the whole web app (admin scales every step down):

| Utility | Member | Used for |
|---|---|---|
| `rounded-full` | round | avatars, status dots, the slider thumb |
| `rounded-sm` | 4px | badges, skeleton bars, small toggles |
| `rounded-md` | 6px | buttons, inputs, selects, chips, menu items, nav items |
| `rounded-lg` | 8px | `Card` (default), trade panels, the sign-in card, dialogs |
| `rounded-xl` | 12px | standalone surfaces that predate the palette |

A `Card` is inset `py-5` with `px-5` on its header, content and footer; cards that hold a table or
an empty state pass `py-0`. Font: Inter Variable (`@fontsource-variable/inter`) for the whole web
app, admin console included; headings are the same family, bold. Control heights come from scope
tokens (`--control-h-sm` / `--control-h` / `--control-h-lg`): 36 / 44 / 48px in the member scope
(44px touch targets), 32 / 36 / 40px in admin. A `theme-admin:` Tailwind variant tunes shared
components for the console. Two scopes: `.theme-app` (public + member app) and `.theme-admin`
(admin console, denser); `.dark` flips both.

### Brand

| ID | Rule |
|---|---|
| WSH-50 | The mark is "Rising ox": an ox head with an up arrow cut out of its face, in one colour. It is drawn once, in `shared/components/brand-mark.vue`, and sits on a rounded tile (`bg-logo-tile text-logo-mark`) beside the wordmark "Oxbourse" wherever the logo shows: public header and footer, sign-in, the member rail, the admin sidebar and the admin sign-in. |
| WSH-51 | Icons in `apps/web/public`: `favicon.svg` and `favicon.ico` (16 / 32 / 48 px, gold on near-black), `apple-touch-icon.png` (180 px), `site.webmanifest` with 192, 512 and a maskable 512 px icon, and `og-image.png` (WEB-12b). `theme-color` is `#0B0E11`. |
| WSH-52 | Mail masthead: the mark and "Oxbourse", gold on a near-black band. The mark is drawn with table cells, so it shows without loading images. |

The mark and two alternatives live in `mockups/oxbourse/logo-oxb-15-46/`; its `build.mjs --apply <a|b|c>`
rewrites `brand-mark.vue` and the web icons (the mail bitmap in
`packages/email/src/components/brand-masthead.tsx` is redrawn by hand).

### Base components (`apps/web/app/shared/ui`)

- **Button** variants: `primary` and `default` (gold fill, dark text; one primary per screen;
  disabled turns surface 2 with muted text), `buy` / `sell` (up / down fills for order buttons),
  `outline` (card fill, 1px border, gold border on hover), `ghost` (borderless, icon buttons),
  `store` (ink tile for App Store / Google Play, `size="store"`), `secondary`, `destructive`,
  `link` (`text-link`). All are `rounded-md` with a 2px gold focus ring. Sizes `sm` 36px,
  `default` 44px, `lg` 48px.
- **Input / Textarea / Select**: control height, 1px border, `rounded-md`, gold border and soft
  gold ring on focus.
- **PinInput**: six equal boxes across the field's width, 56px tall, large tabular digits.
- **Chip**: 32px, `rounded-md`; `selected` is a gold tint with `text-link`.
- **Badge** `variant="soft"` with `tone` = `danger` / `warning` / `success` / `accent` / `muted`:
  tinted fill with the text shade of the same hue, 11px extra-bold, `rounded-sm`; status pills in
  admin tables and detail pages. Lookup tables type their entries as `SoftBadge` and spread them
  onto `<Badge>` or a grid `badgeCell`.
- **TabsList** scrolls sideways when its tabs are wider than the screen.
- **Admin data grid** (`apps/web/app/features/admin/ag-grid.ts`): AG Grid Quartz on the tokens:
  header on `secondary` with 11px semibold muted labels, accent-surface hover and selection, no
  outer border (the card draws it), gridlines on both axes. `row-class` needs `RowStyleModule`,
  registered with the other modules.

### Home (`/`)

The header (logo, public nav, language, colour mode, Sign in and Get started), then a hero: the
title, one line, Get started (to sign-in) and Trade now, three proof points; beside it (under it on
a phone) the market overview: tabs Hot / Gainers / Losers / New over the spot markets, each row the
pair, last price and 24h change, a skeleton while loading and an error with a retry. Under the hero
a ticker strip of every spot market, the five products (spot, USDT-M futures, binary options, copy
trading, demo faucet) as cards, and a call to action to the faucet. The last price and the 24h change
come from `listSpotMarkets` (SPT-31, XUI-29), no session needed; with one, the `ticker.<symbol>`
stream moves the price once it has spoken. `—` shows when there is none.

### Sign-in card (`/sign-in/**`)

From `lg` up the card (420px max, 32px padding, title on the left) sits beside a short pitch: one
title, one line on the emailed 6-digit code and the four products. On a phone the card drops its
frame and fills the width. The email field takes focus on arrival. Social buttons appear only for
providers whose client id is configured; the "or" divider appears only when both social buttons
and the email form are shown. The code step: six boxes, the first focused, a pasted or typed code
submits itself once all six digits are in, a "new code in m:ss" timer before the resend link.
Consent and restore use the same card.
