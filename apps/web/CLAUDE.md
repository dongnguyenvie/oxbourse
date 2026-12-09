# apps/web

Nuxt 4 (srcDir `app/`, `~` = `app/`) + shadcn-vue + Tailwind 4 + Pinia + Orval (REST), port 3001: the web
app, the public legal pages and the admin console. Map, reasons and worked examples:
`docs/web-architecture.md`; tokens and theming: `docs/design-guidelines.md`. Rules:
`apps/specs/specs/boilerplate/engineering.md` (*Web structure*, *Web data access*, *Web errors*,
*Web i18n*, *Web app shell*, *Web design tokens*, *Web UI states and formatting*). Workflow:
`docs/workflow.md`.

## Rules that matter most

1. Layers `pages → views → features → shared → core`, and `layouts → shell`; `shared/` and `core/`
   import no feature, features import no view (ENG-380, ENG-459).
2. A page holds only `definePageMeta`, its params and one `views/<same path>/view.vue` (ENG-460); a
   view composes the screen and never calls the API (ENG-461).
3. Outside a feature, import only its barrel `~/features/<x>`; inside, relative paths (ENG-458). The
   feature graph has no cycle: a lower feature raises an `AppEvents` event instead (ENG-459).
4. Nothing is auto-imported: `vue`, `#imports`, `pinia`, `#components`, `~/shared/ui/<part>`, `.vue`
   default imports (ENG-382).
5. A component used by one page sits next to its view; by two pages with a domain, in
   `features/<x>/components/`; without a domain, in `shared/` (ENG-462).
6. The API is called only through the service layer Orval generates from `apps/rust-api/openapi.yaml`
   into `core/api/__generated__/{member,admin}/<tag>/` (`pnpm --filter web api:generate`); no
   hand-written URL, `fetch` or payload type outside `core/api` (ENG-131, ENG-430).
7. Only composables, `*-api.ts` topic files, stores, plugins and server routes call services
   (ENG-386): generated hooks / services in the member app, `adminCall` over the admin services in
   the console (ENG-431). No client cache beyond vue-query; composables expose `refresh()` /
   `loadMore()` (ENG-433).
8. Shared state is a Pinia store `features/<x>/<x>-store.ts`, options syntax, id = file name without
   `-store`; no `useState` (ENG-410..412).
9. A failure is an `ApiFailure`; actions return `Promise<ApiFailure | null>` or `ActionResult<T>`;
   copy goes through `useErrorMessage(ns)`; error codes are constants (ENG-300..303, ENG-307).
10. Every path comes from `ROUTES` (`core/navigation/routes.ts`); a new `/app/**` or `/admin/**`
    page gets `false` under `i18n.pages` in `nuxt.config.ts` (ENG-385).
11. UI text is a key in `i18n/locales/en.json` and `vi.json`, namespace = feature folder in
    camelCase; plurals use the pipe form, never `_one` / `_other` (ENG-84..88).
12. Colours, font sizes and control heights are Tier 2 tokens and named steps, never hex or
    Tailwind palette classes (ENG-140..142).
13. Dates and durations go through `useFormat()` / `formatDuration` (ENG-143, ENG-144).
14. Every package in `package.json` is used (ENG-262); `shared/ui` holds only parts the app renders
    (ENG-263).

## Generators

```sh
pnpm gen:page <route> [--layout <name>] [--feature <x>] [--title "Title"]   # = gen web:page
pnpm gen:feature <name>                                                     # = gen web:feature
pnpm gen web:admin-page <area> --permission <KEY> [--icon <LucideName>]
```

`--dry` prints the plan; `pnpm gen <target> --help` shows every flag (ENG-510..514).

## Gates

```sh
pnpm --filter web check-types     # check-web-api + check:web-structure (R1..R6), then nuxt typecheck
pnpm check:deps
pnpm check:errors
pnpm check:i18n                   # a literal @ is {'@'} (ENG-87)
pnpm lint:names
pnpm --filter web lint
pnpm typecheck:all                # before syncing
```

Never run `nuxt build` and `nuxt typecheck` at the same time (both write `.nuxt/`).
