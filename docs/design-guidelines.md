# Design guidelines

How theming works in `apps/web`. The token values and their uses are specified in
`apps/specs/specs/oxbourse/web-shell.md` *Design tokens*; the rules components follow are
engineering.md ENG-140..142 (tokens, sizes, base components) and ENG-143..146 (formats, errors,
loading). The visual reference is the OXB-15.40 mockup canvas (the oxbourse palette: Home,
Sign-in and the spot Trade screen, dark and light, desktop and mobile).

- **Single source of truth:** `apps/web/app/assets/css/main.css` (Tailwind v4, CSS-first: there is
  no `tailwind.config.*`; everything is declared in CSS via `@theme`). Its header comment describes
  the palette ("the oxbourse palette": dark first, gold accent, green up / red down).
- **Live preview:** `/design-system` (dev only) renders every token, the type scale and the ui
  components.

## Three tiers

| Tier | What | Who may reference it |
| --- | --- | --- |
| 1. Primitives | Raw hex values: gold, grey and night neutrals, up / down and status colours | `main.css` only |
| 2. Semantic | The shadcn set (`background`, `foreground`, `card`, `primary`, `muted`, `destructive`, `border`, `ring`, `sidebar-*`, `chart-1…5`, …) plus `success`, `warning`, `info`, market direction `up` / `down`, `link` (text in the accent hue), `primary-hover` and `soft-foreground` | **The only tier components may use** (ENG-140), via Tailwind utilities (`bg-primary`, `text-muted-foreground`, `text-up`, …), plus `bg-brand` (the gold fill), `bg-logo-tile` / `text-logo-mark` (the logo, WSH-50), `bg-image-scrim` and `num` (tabular figures) |
| 3. Scopes | `.theme-app` (public pages and member app) and `.theme-admin` (admin console: denser radius and controls) | Layout files only |

Why three tiers: a component that names a primitive cannot follow dark mode or the admin scope, so
a palette change would mean editing every component. Naming the role (`primary`, `up`) instead
lets `main.css` change the value once.

## Scopes

| Surface | Layout | Scope class |
| --- | --- | --- |
| Public pages, legal pages | `layouts/default.vue` | `.theme-app` |
| Sign in, onboarding | `layouts/auth.vue` | `.theme-app` |
| Member app (`/app/**`) | `layouts/app.vue` | `.theme-app` |
| Admin console (`/admin/**`) | `layouts/admin.vue` | `.theme-admin` |

Each layout applies its scope class twice: on its root `<div>` and on `<html>` via
`useHead({ htmlAttrs })`. The html-level class is needed because Dialog, Sheet, Select,
DropdownMenu and Tooltip teleport to `<body>`, outside the layout tree.

## Dark mode

- `@nuxtjs/color-mode` (`classSuffix: ''`) toggles `.dark` on `<html>`; the preference persists in
  `localStorage` (`nuxt-color-mode`).
- Toggle: `shared/components/color-mode-toggle.vue`.
- Tokens flip by themselves, so app code never writes `dark:bg-…` variants; the `dark:` variants
  inside stock `shared/ui/*` parts are fine because they reference tokens.

## Where to look

| Need | Look at |
|---|---|
| A token's value and use (gold for the one primary action, up / down for market direction, radius map) | `web-shell.md` *Design tokens* |
| Which classes a component may use; adding a token | ENG-140 |
| Font sizes and control heights; adding a named step | ENG-141 |
| Form controls and tables | ENG-142 (`shared/ui`: `Input`, `Select`, `Table`, …) |
| Dates, durations, form errors, loading states | ENG-143..146 |
| Adding or removing a shadcn part | ENG-263 (shadcn CLI, `components.json`) |
