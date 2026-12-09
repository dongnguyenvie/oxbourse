# Design guidelines

How theming works in `apps/web`. The token values and their uses are specified in
`apps/specs/specs/boilerplate/web-shell.md` *Design tokens*; the rules components follow are
engineering.md ENG-140..142 (tokens, sizes, base components) and ENG-143..146 (formats, errors,
loading). The visual reference is [`mockups/boilerplate-redesign.html`](../mockups/boilerplate-redesign.html).
Mobile uses the same palette through `apps/mobile/src/shared/theme/colors.ts` and its theme tokens (ENG-132,
ENG-374).

- **Single source of truth:** `apps/web/app/assets/css/main.css` (Tailwind v4, CSS-first: there is
  no `tailwind.config.*`; everything is declared in CSS via `@theme`). Its header comment describes
  the palette ("Ember & Plum").
- **Live preview:** `/design-system` (dev only) renders every token, the type scale and the ui
  components.

## Three tiers

| Tier | What | Who may reference it |
| --- | --- | --- |
| 1. Primitives | Raw hex ramps: plum, ember, warm neutral, action and status colours | `main.css` only (the plum ramp is also exposed as `bg-plum-50 …` for chips) |
| 2. Semantic | The shadcn set (`background`, `foreground`, `card`, `primary`, `muted`, `destructive`, `border`, `ring`, `sidebar-*`, `chart-1…5`, …) plus `success`, `warning`, `info`, the action colours (`like`, `pass`, … in `main.css`) and `soft-foreground` | **The only tier components may use** (ENG-140), via Tailwind utilities (`bg-primary`, `text-muted-foreground`, `text-like`, …), plus the gradient utilities `bg-brand`, `bg-plum`, `bg-photo-overlay`, `text-brand` |
| 3. Scopes | `.theme-app` (public pages and member app) and `.theme-admin` (admin console: denser radius and controls) | Layout files only |

Why three tiers: a component that names a primitive cannot follow dark mode or the admin scope, so
a palette change would mean editing every component. Naming the role (`primary`, `like`) instead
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
| A token's value and use (brand gradient for the one primary action, action colours as icon and fill colours only, radius map) | `web-shell.md` *Design tokens* |
| Which classes a component may use; adding a token | ENG-140 |
| Font sizes and control heights; adding a named step | ENG-141 |
| Form controls and tables | ENG-142 (`shared/ui`: `Input`, `Select`, `Table`, …) |
| Dates, durations, form errors, loading states | ENG-143..146 |
| Adding or removing a shadcn part | ENG-263 (shadcn CLI, `components.json`) |
