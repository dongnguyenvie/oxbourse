# Web architecture

How `apps/web` (Nuxt 4.6, Vue 3.5, Vite 8, Tailwind 4, shadcn-vue, Pinia, Vue Query, Orval) is laid out and
what may import what. The rules with IDs live in `apps/specs/specs/oxbourse/engineering.md`
*Web structure* (ENG-380..386, ENG-410..412, ENG-458..463), *Web data access* (ENG-131, ENG-431..433),
*Web errors* (ENG-300..307), *Web i18n* (ENG-84..88), *Web app shell* (ENG-260..263) and *Web
design tokens* (ENG-140..142); this page is the map and the reasons.

## Layout

```
apps/web/
  app/                      srcDir, `~` = app/
    pages/                  routes only: definePageMeta + params → one view
    views/                  one folder per page, same path
      admin/users/[id]/
        view.vue            the screen behind pages/admin/users/[id].vue
        profile-tab.vue     parts only this screen uses
    features/<feature>/     one product feature
      index.ts              public API: the only thing outside code imports
      components/ composables/
      <feature>-store.ts  <feature>-types.ts  <topic>.ts
    shared/                 no domain
      ui/                   shadcn-vue parts (CLI output, PascalCase files)
      components/ composables/ utils/
    core/                   infrastructure: api, session, analytics, events,
      api/                  client.ts (the one fetch wrapper), realtime.ts (WebSocket), api-errors,
                            composables/use-api-config.ts, __generated__/{member,admin}/<tag>/
                            (Orval output, gitignored)
                            navigation (ROUTES), shell stores, runtime config
    layouts/                Nuxt layouts
    shell/                  parts only layouts use (rail, tab bar, headers, admin sidebar)
    middleware/ plugins/ assets/
    app.vue error.vue
  server/                   Nitro routes and plugins
  i18n/ public/ nuxt.config.ts orval.config.ts
```

`app/shared/` is the app's folder for code without a domain. It is not Nuxt 4's root `shared/`
(`#shared`, code for both app and server), which this app does not use.

Read `features/settings` (composables over the generated Vue Query hooks, one per screen area) and
`features/support` (a `*-api.ts` topic file for a page without Vue Query) before adding a feature.

## Layers

```
pages → views → features → shared → core
layouts → shell ↗
```

- A page imports only `#imports`, `vue`, `ROUTES` (for `definePageMeta`) and its own view (R1).
- A view never imports another view folder and never calls the API: no generated hook or service in
  a `.vue` file (R2, ENG-386).
- Outside a feature, only its barrel `~/features/<x>` is imported (R4). Exceptions are listed in
  `ALLOW_DEEP` in `scripts/check-web-structure.mjs`: `features/admin/ag-grid` and
  `features/admin/components/data-grid.vue` carry AG Grid (~670 kB) and an import side effect, so
  they stay out of the admin barrel. Nitro code in `server/` imports a feature's `.ts` files by path,
  because a barrel also re-exports `.vue` files.
- `shared/` and `core/` import no feature, view or shell part; features import no view (R5).
- The feature graph is one-way (R5). When a lower feature has to tell a higher one something,
  it raises an event on `core/events/app-events.ts`; the owner declares the event next to its
  types by augmenting `AppEvents`:

  ```ts
  // features/orders/orders-types.ts
  declare module '~/core/events/app-events' {
    interface AppEvents {
      'order.placed': { orderId: string };
    }
  }
  // orders/components/order-form.vue:   emitAppEvent('order.placed', { orderId });
  // wallet/composables/use-balance-events.ts: onAppEvent('order.placed', ({ orderId }) => …);
  ```

  UI that combines features is composed one level up: a feature exposes a
  named slot that the app layout fills with another feature's component.

## Imports

Nothing is auto-imported or auto-registered (`imports.autoImport: false`,
`components.dirs: []`), so every file says where its names come from (R6):

| Name | From |
|---|---|
| `ref`, `computed`, `watch`, `onMounted`, `nextTick` | `'vue'` |
| `useRoute`, `useHead`, `navigateTo`, `definePageMeta`, `useI18n`, `useLocalePath`, `useRuntimeConfig` | `'#imports'` |
| `defineStore`, `storeToRefs` | `'pinia'` |
| `NuxtLink`, `NuxtPage`, `NuxtLayout`, `ClientOnly` | `'#components'` |
| shadcn parts | `'~/shared/ui/<part>'` (`import { Button } from '~/shared/ui/button'`) |
| other components | default import of the `.vue` file, PascalCase (`import SharedSpinner from '~/shared/components/spinner.vue'`) |
| a feature's API | `'~/features/<x>'` |
| generated services, hooks and models | `'~/core/api/__generated__/<member or admin>/<tag>/<tag>'` and `…/models`, from composables and `*-api.ts` files only; never another file under `__generated__` (ENG-131, ENG-386) |
| the fetch wrapper, `readApiError`, `ActionResult` | `'~/core/api/client'`, `'~/core/api/api-errors'` (ENG-431) |

`$t` / `$te` and `<i18n-t>` in templates are vue-i18n globals, and `$fetch` is a Nuxt global (never
import it from `.nuxt/fetch`). Nitro keeps its own auto-imports (`defineEventHandler`, `readBody`);
`useRuntimeConfig` and `defineNitroPlugin` come from `'#imports'`.

## Where code goes

| Kind of code | Place | Rule |
|---|---|---|
| A route | `pages/<path>.vue`, thin | ENG-460 |
| A screen | `views/<path>/view.vue` + its parts | ENG-461 |
| A component used by one page | next to that page's `view.vue` | ENG-462 |
| A component used by two pages, with a domain | `features/<x>/components/`, exported from the barrel | ENG-462 |
| A component with no domain | `shared/components/`; a primitive: `shared/ui/`; only layouts: `shell/` | ENG-462, ENG-263 |
| An API operation | the API (`apps/rust-api`, `pnpm --filter rust-api openapi`); the web gets it from the tag module Orval generates, nothing to write | ENG-131, ENG-66 |
| Running it | a feature composable over the generated hook, an admin composable over the `admin` output, or a generated function from a `*-api.ts` file where Vue Query is absent | ENG-386, ENG-431 |
| A realtime event | handled in `core/api/realtime.ts` and the composable that owns the subscription | ENG-38 |
| State shared beyond one component | `features/<x>/<x>-store.ts` (Pinia, options syntax) | ENG-410..412 |
| A failure | `ApiFailure`, shown through `useErrorMessage(ns)` | ENG-301..303 |
| A route path | `ROUTES` in `core/navigation/routes.ts` | ENG-385 |
| UI text | `i18n/locales/en.json` + `vi.json`, namespace = feature folder in camelCase | ENG-84..88 |
| A date or duration | `useFormat()` / `formatDuration` | ENG-143, ENG-144 |
| A colour or size | a Tier 2 token or named step (`docs/design-guidelines.md`) | ENG-140, ENG-141 |

## Routes

`ROUTES` (`core/navigation/routes.ts`) builds every path through `page('/admin/users')` or
`pageWith('/admin/users/:id()')`, typed by the paths the typed router (`experimental.typedPages`)
generates from `app/pages`. A typo or a removed page fails `check-types`. `localePath` takes
`{ path: ROUTES.public.<x> }`. Only public pages get a `/vi/` prefix: every `/app/**` and `/admin/**`
page has an entry set to `false` under `i18n.pages` in `nuxt.config.ts` (`gen:page` adds it).

## API layer

The API contract is `apps/rust-api/openapi.yaml`, written by `pnpm --filter rust-api openapi`.
`apps/web/orval.config.ts` turns it into two outputs under `app/core/api/__generated__/`: `member`
(the member tags, for the member app) and `admin` (the `admin-*` tags, used only by `features/admin*`,
ENG-384). Each is one folder per OpenAPI tag, which is one API module (ENG-58): typed functions, Vue
Query hooks and models, all calling `core/api/client.ts`, the one fetch wrapper (base URL from
`useApiConfig()`, bearer, refresh on 401, `Accept-Language`, problem+json read into `ApiFailure` by
`code`). To see everything the web calls on a tag, open `__generated__/member/<tag>/`. The output
is gitignored and rebuilt by `pnpm --filter web api:generate` (part of `pnpm generate`, ENG-545).

Only code outside `.vue` files calls the API (composables, `*-api.ts` files, stores, plugins, server
routes; ENG-386), always through a generated tag module: no hand-written URL or `fetch`, no
hand-written payload type (`pnpm check:api:web`, ENG-66, ENG-131). The member Vue Query client
keeps no data across mounts, so composables expose `refresh()` / `loadMore()` (ENG-433). Realtime is
one WebSocket to `/v1/realtime` in `core/api/realtime.ts`, with typed events from the generated
models. The client maps the close codes of ENG-37: `4001` (session ended) refreshes the token once
and reconnects, and signs out when the refresh fails or the socket is refused again right after
opening; `4008` (too slow) and `1001` (server shutting down) reconnect on backoff and refetch on the
next open; `4029` (too many sockets) stops reconnecting; any other close backs off. After the API changed: `pnpm --filter rust-api openapi`, `pnpm --filter web api:generate`. A new
tag in use is added to `MEMBER_TAGS` or `ADMIN_TAGS` in `orval.config.ts`; a generated tag no feature
uses is removed from it.

## Generators

```sh
pnpm gen:page admin/users/[id] --layout admin --feature admin-users --title "User"
pnpm gen:feature promo-banner
pnpm gen web:admin-page badges --permission SUPPORT_READ --icon Award
pnpm gen web:composable support use-submit-support-request --operation submitSupportRequest
```

`gen:page` (alias of `gen web:page`) writes the page and its view, adds `i18n.pages` (`false`) for
app, admin, sign-in and onboarding routes, the title key in `en.json` / `vi.json` (the VI copy is
marked `(cần dịch)` for translation) and a `ROUTES` entry. `gen:feature` (alias of
`gen web:feature`) writes the barrel, `<name>-types.ts` and the `components/`, `composables/`
folders. `web:admin-page` adds a console area on top: `features/admin-<area>`, the page,
`nav.admin.<key>` and an `ADMIN_NAV` entry under a `PermissionKey` (ENG-384).
`web:composable` writes `composables/use-<name>.ts`; with `--operation <operationId>` it reads
`apps/rust-api/openapi.yaml`, adds the operation's tag to `orval.config.ts` when missing and calls the
generated service in the style of ENG-433 (a GET fills state on mount with `refresh()`, a GET with
`first` / `after` is a page with `loadMore()`, `--get` makes a one-shot `get()`, any other method
an action returning its failure), or through `adminCall` in a console area (`features/admin-*`);
`--export` adds it to the barrel. Every target refuses to overwrite, takes `--dry` and `--help`,
and prints follow-ups under `next:` (ENG-510..515).

## Gates

| Command | Checks |
|---|---|
| `pnpm --filter web check-types` | `check:api:web` and `check:web-structure`, then `nuxt typecheck` (typed routes included) |
| `pnpm check:web-structure` | R1 page, R2 view, R4 barrel, R5 layers and feature cycles, R6 tag ↔ import (ENG-463) |
| `pnpm check:api:web` | no direct `fetch` / WebSocket to the API outside `core/api` and `core/session`, no import of `__generated__` internals other than a tag module or its models, no member tag in the admin output or the other way round, no generated tag nothing uses; a generated import in a `.vue` file (ENG-66, ENG-131, ENG-386) |
| `pnpm check:deps` | every web dependency is used (ENG-262) |
| `pnpm check:errors` | no quoted error code outside the constants (ENG-307) |
| `pnpm check:i18n` | EN / VI parity, unknown or unreferenced keys, bare template text, messages that do not compile (a bare `@` is written `{'@'}`) (ENG-84..88) |
| `pnpm lint:names` | kebab-case under `apps/web/app` and `apps/web/server` |
| `pnpm --filter web lint` | ESLint on `.ts` and `.vue` (`vue/no-undef-components`, …) |

`pnpm typecheck:all` runs the first six, with `check:api:web` as its own step; `lint:names` and `lint` are run on their own.

## Worked examples

### Add a page

1. Spec rule first (`apps/specs/specs/oxbourse/<area>.md`).
2. `pnpm gen:page app/settings/badges --layout app --feature settings --title "Badges"` writes
   `pages/app/settings/badges.vue`, `views/app/settings/badges/view.vue`, the title key in both
   locales, `ROUTES` and `i18n.pages`.
3. Build the screen in `view.vue`; parts only it uses sit next to it.
4. `pnpm check:i18n`, `pnpm --filter web check-types` (it runs `check:web-structure` too).

### Add a query to a feature

1. The API operation exists (`docs/rust-api-architecture.md`) and `pnpm generate` ran, so
   `__generated__/member/<tag>/` has it.
2. A composable in `features/settings/composables/use-badges.ts`
   (`pnpm gen web:composable settings use-badges --operation myBadges` starts it) calls the generated
   service of the tag module and returns state, `refresh()` and an `ApiFailure | null` (ENG-302,
   ENG-433); see `use-data-export.ts` for the real thing:

   ```ts
   import { myBadges } from '~/core/api/__generated__/member/users/users';
   import { errorFailure, type ApiFailure } from '~/core/api/api-errors';

   async function refresh(): Promise<ApiFailure | null> {
     try {
       badges.value = (await myBadges()).badges;
       return null;
     } catch (e) {
       return (failure.value = errorFailure(e));
     }
   }
   ```

3. Export it from `features/settings/index.ts`; the view imports it from `~/features/settings`.

### Add an admin console area

`pnpm gen web:admin-page badges --permission SUPPORT_READ --icon Award`, then fill
`features/admin-badges` with composables that call the `admin` output through `adminCall` (ENG-431) and the view with the
shared grid (`features/admin/components/data-grid.vue`).

## Lessons

- `modules/` is reserved by Nuxt: every `modules/*/index.ts` is loaded as a Nuxt module, so
  feature folders are `features/` (same as mobile `src/features/`).
- Nuxt 4 once pulled a second `vue`; vue-i18n then augmented the wrong copy and every `$t` failed
  typecheck. The fix is one `vue` version: bump it in `apps/web/package.json` and run
  `pnpm install`, never `pnpm dedupe` (ENG-534, ENG-535). One `vite` for the whole workspace too
  (`apps/specs` is on Vite 8 like Nuxt), or `nuxt.config.ts` fails on the Tailwind plugin type.
- Vite 8 (Rolldown) takes `manualChunks` only as a function, and a group that matches a dependency
  pulls the Vue runtime into it, so the entry loaded AG Grid on every page. The config has no manual
  chunks; check the entry size if you add one.
- shadcn-nuxt treated every entry under its folder as a component folder: `cn()` lives in
  `shared/utils/cn.ts`, not `shared/ui/utils.ts`. The module is not installed any more; the
  shadcn CLI only needs `components.json`.
- A barrel must not re-export a file with an import side effect or a heavy library.
- `core/navigation/routes.ts` is also compiled by the Nitro project, where the router types do
  not exist; the path helpers accept any string there.
- `nuxt build` and `nuxt typecheck` both write `.nuxt/`: never run them at the same time.
- `nuxt dev` listens on `::1` only by default; for a browser that needs IPv4, start it with
  `pnpm --filter web dev --host 127.0.0.1`.
