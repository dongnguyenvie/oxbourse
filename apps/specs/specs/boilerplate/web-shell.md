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
are in [Web](/specs/boilerplate/web) and [Admin](/specs/boilerplate/admin); this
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
| App | `/app/home`, `/app/members`, `/app/chats`, `/app/chats/[id]` (conversation id), `/app/photos`, `/app/settings` | `app` | session |
| Admin | `/admin/sign-in` | none (own card) | signed-out admin (a session is sent on to `/admin`) |
| Admin | `/admin`, `/admin/reports`, `/admin/reports/[id]`, `/admin/photos`, `/admin/flags`, `/admin/users`, `/admin/users/[id]`, `/admin/ban-list`, `/admin/audit`, `/admin/support`, `/admin/config`, `/admin/admins`, `/admin/account` | `admin` | admin session with the screen's permission ([Admin](/specs/boilerplate/admin#screens)) |

| ID | Rule |
|---|---|
| WSH-1 | Routes are the table above. Paths live in `apps/web/app/core/navigation/routes.ts`; nothing else hard-codes them. |

## Access rules

Member routes: `middleware/member-auth.global.ts`, reading `useSession()` state
after the API plugin restored the session. Same order as mobile (ACC-123).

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
| WSH-32 | **app** — mobile-like: a bottom tab bar (Home, Members, Chats, Settings — same order as the mobile app) below `md`; from `md` up the tabs move to a left rail and content stays in a phone-width column. |
| WSH-33 | **admin** — collapsible sidebar with the screens the admin's permissions allow (from `adminMe`), and a header with language switcher, colour mode and the profile menu (email, role, Account, Sign out). |

## Language

| ID | Rule |
|---|---|
| WSH-40 | English and Vietnamese, default English. Messages in `apps/web/i18n/locales/{en,vi}.json`; both files carry the same keys. Key naming, plurals and the bare-text rule: engineering ENG-84..88 (`pnpm check:i18n`). |
| WSH-41 | No browser detection (APP-2): the first visit is English. The language switcher stores the choice in the `hf_locale` cookie, re-applied on load. |
| WSH-42 | Public pages: `/` is English, `/vi/...` Vietnamese (`prefix_except_default`); the member app, admin and sign-in are unprefixed (WEB-12a). The public pages are server-rendered via route rules (the rest stays SPA, WEB-10). |
| WSH-43 | No UI string is hard-coded in components, units and alt text included. The one exception is the dev-only `/design-system` gallery, whose sample copy is fixture data (it 404s in production builds). |

## Design tokens

"Ember & Plum" (reference: `mockups/boilerplate-redesign.html`, sections 01 and
07), defined once in `apps/web/app/assets/css/main.css`:

| Token | Light | Dark | Use |
|---|---|---|---|
| `primary` | plum 600 `#6A35F0` | plum 300 `#B69CFF` | links, selected state, flat buttons, focus |
| `bg-brand` | `#F43F73 → #FF5A5F → #FF8A3D` (135°) | same | the ONE primary action per screen |
| `bg-plum` | `#6A35F0 → #9B5CFF` | same | secondary emphasis, own chat bubbles |
| `background` | warm canvas `#FBF8F6` | `#110D19` | page |
| `card` | `#FFFFFF` | `#1A1424` | surfaces |
| `secondary` / `muted` | `#F6F1EE` | `#221A2F` | surface 2, chips |
| `foreground` | ink `#1B1530` | `#F4F0FA` | body text |
| `soft-foreground` | `#4B4360` | `#CFC6DE` | secondary copy (leads, card subtitles) |
| `muted-foreground` | `#7A718B` (AA on canvas) | `#9A90AD` | hints, captions |
| `border` / `input` | `#ECE4DF` | `#2E2540` | hairlines, 1.5px input borders |
| `ring` | plum 500 `#7C4DFF` | plum 300 | focus ring |
| `ink` | `#1B1530` | `#FFFFFF` | store buttons, Apple sign-in |
| `success` / `danger` / `info` / `accent` / `warning` | `#10B981` / `#F43F5E` / `#3B82F6` / `#A855F7` / `#F5B83D` | same | status and action accents |
| `plum-50 … plum-900` | `#F5F0FF … #26124F` | 50/100 darkened | chips, badges |
| `spotify` / `facebook` | `#1DB954` / `#1877F2` | same | Spotify card button, Facebook sign-in |
| `bg-photo-overlay` | transparent → `rgb(10 6 20 / 85%)` | same | scrim under text on photo cards and tiles |

Font sizes are Tailwind's steps plus `text-4xs` 9px, `text-3xs` 10px,
`text-2xs` 11px, `text-13`, `text-15` (member body copy and inputs), `text-26`
(card and page titles) and `text-28` (profile name, large counters); rules in
engineering.md ENG-140..142.

Radius 1rem (cards `rounded-xl` = 24px, inputs 14px, buttons pill) in the
member scope, 0.625rem in the admin console. One mapping for the whole web app
(member scope; admin scales every step down from its 0.625rem base):

| Utility | Member | Used for |
|---|---|---|
| `rounded-full` | pill | buttons, chips, badges, avatars, round icon buttons |
| `rounded-[calc(var(--radius)-2px)]` | 14px | inputs, textareas, selects, native form fields |
| `rounded-sm` / `rounded-md` | 10 / 12px | menu items, small tiles inside a card, thumbnails |
| `rounded-lg` | 16px | nested surfaces inside a card (sections, list frames, notes) |
| `rounded-xl` | 24px | `Card` (default), dialogs (default), standalone surfaces, FAQ list |
| `rounded-[1.625rem]` | 26px | cards, the full profile and their skeletons |
| `rounded-2xl` | 32px | the sign-in card, the landing hero visual and welcome dialogs only |

A `Card` is inset `py-6` with `px-6` on its header, content and footer;
cards that hold a table or an empty state pass `py-0`. Fonts: Plus Jakarta Sans Variable
for UI, Fraunces Variable (`font-display`) for display headings, both from
`@fontsource-variable/*`; the admin console uses the same fonts. Accent colours
are icon / fill colours, never text colours: text that carries meaning uses
`success` / `destructive` / `info`, AA-contrast shades of the same hues.

Two scopes: `.theme-app` (public + member app) and `.theme-admin` (admin
console, denser); `.dark` flips both. Control heights come from scope tokens
(`--control-h-sm` / `--control-h` / `--control-h-lg`): 38 / 48 / 52px in the
member scope, 32 / 36 / 40px in admin. A `theme-admin:` Tailwind variant tunes
shared components for the console.

### Base components (`apps/web/app/shared/ui`)

- **Button** variants: `primary` (brand gradient, one per screen), `plum`
  (plum gradient), `outline` (the mockup's "ghost": card fill, 1.5px border,
  plum border on hover), `ghost` (borderless, icon buttons), `store` (ink tile
  for App Store / Google Play, with `size="store"`, 52px), `default` (flat
  plum, dense UI), `secondary`, `destructive`, `link`. All are pills with a
  3px plum focus ring. Sizes `sm` 38px, `default` 48px, `lg` 52px.
- **Input / Textarea / Select**: 52px inputs (48px selects), 1.5px border,
  14px radius, plum border and 4px soft plum ring on focus.
- **PinInput**: separate 48×58px boxes, 10px gap, large digits.
- **Chip**: 30px pill; `selected` switches to plum 50 / plum 700.
- **Badge** `variant="soft"` with `tone` = `danger` / `warning` / `success` /
  `plum` / `muted`: tinted fill with the AA text shade of the same hue, 11px
  extra-bold; status pills in admin tables and detail pages. Lookup tables
  type their entries as `SoftBadge` and spread them onto `<Badge>` or a grid
  `badgeCell`.
- **Admin data grid** (`apps/web/app/features/admin/ag-grid.ts`): AG Grid Quartz on the tokens:
  header on `secondary` with 11px extra-bold muted labels, plum-50 hover and
  selection, no outer border (the card draws it), gridlines on both axes.
  `row-class` needs `RowStyleModule`, registered with the other modules.


### Sign-in card (`/sign-in/**`)

One centred card (420px max, 32–36px padding) with a gradient brand tile and a
Fraunces title. Social buttons appear only for providers whose client id is
configured; the "or" divider appears only when both social buttons and the
email / phone form are shown. A text link switches between phone and email.
The code step uses six large OTP boxes. Consent and restore use the same card.
