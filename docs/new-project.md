# Start a new project from this repo

How to start a new product from this monorepo: clone it, rename it, delete the apps you do not
build, strip the demo modules you do not need, keep the foundation, and then plan and build the new
business with the in-repo task system. Written
for the owner and for agents working the clone plan. Rules are cited by ID (`engineering.md`);
commands are the ones in `package.json` files and `scripts/` (ENG-536).

Examples use `acme` (kebab-case name), `Acme` (display name) and `ACM` (task prefix). Replace all
three with the new project's names.

## 0. Intake: the agent asks first

An agent that starts a new project from this repo asks before it clones, renames, strips or plans
anything: a wrong name, a module kept by mistake or a plan cut the wrong way costs every worker of
the run. It asks only what the code, the spec and this guide cannot answer, in short rounds of at
most four questions (a question tool with 2–4 options and the recommended one first, when the agent
has one), each option saying what it changes. It never starts §3.1 on an answer it guessed.

**Round 1: the product.** Answers go into `SUMMARY.md` (§3.3, then §5) and the spec `_index.md`.
The apps question is a multi-select, asked even when the owner seems to want everything: not every
product has an API, a web app and a mobile app. Each option says what goes with it (§2 *Apps*), and
it comes before the demo modules of round 2, since a module that serves only a removed app goes
with it.

| Ask | Why | Default when the owner has no view |
|---|---|---|
| Names: kebab name, display name, task prefix (`acme`, `Acme`, `ACM`) | §3.2, §3.3 | none, always asked |
| What the product is, in one or two lines, and who uses it (members, staff, both) | `CLAUDE.md`, `SUMMARY.md` | none, always asked |
| Apps to build, one or several: `apps/rust-api` (Rust REST API), `apps/web` (member web app, admin console, public pages), `apps/mobile` (iOS / Android app). With `apps/web`, which of its three areas stay | §2 *Apps*; an app not built is deleted whole (§3.9 *An app not built*), not stripped | all three, always asked |
| MVP: the 3–7 features of the first release, and what is explicitly out | the business plans of §5 | none, always asked |
| Money: nothing paid, or paid through the app stores only (SUMMARY.md principle 7) | `subscriptions` store plumbing, §2 | nothing paid |
| Markets: locales (EN / VI today), the product time zone (ENG-89) | i18n keys, `PRODUCT_TIME_ZONE` | EN default, VI, `Asia/Ho_Chi_Minh` |

**Round 2: the foundation.** Answers are the borderline decisions of §2; they go into the strip
plan's *Decisions* (§4) and `scripts/strip-terms.mjs` (§3.5).

| Ask | Why | Default |
|---|---|---|
| Sign-in methods: email OTP, phone SMS, Google, Apple, Facebook | `auth` keeps them all; unused providers lose their config, buttons and copy | email OTP, Google, Apple |
| Which demo modules stay: `chats` (messages only), `photos` (gallery), `safety` (block + report), `moderation` (slim), `subscriptions` (store plumbing); only those the apps kept can use (`subscriptions` needs `apps/mobile`) | §2 *API modules*, and their web / mobile features | the bold default of §2 (keep the demo while building, remove what the product does not use) |
| History: a fresh repo, or keep this repo as `upstream` to cherry-pick foundation fixes | §3.1 | fresh |
| Deploy: one process (`DEPLOY_MODE=single`, memory drivers) or several replicas on Redis (`cluster`, `cmd/worker` beside the API) | ENG-488, ENG-569 | `single` until the first real load |
| Accounts that already exist: Sentry, PostHog, S3 bucket, SMTP / SES, Twilio, OAuth clients, store accounts | §3.3 *Accounts*; a missing one stays a stub (dev) or blocks production (ENG-576) | none yet: dev stubs |

**Round 3: how the work is split and run.** Answers go into the plans (`task-plan`) and the run
(`task-coordinate`).

| Ask | Why | Default |
|---|---|---|
| Plans: the strip first (ACM-1, §4; none when every demo module stays), then one plan per business area or feature; or one plan for the whole MVP | the order of §4 and §5 | the strip, then one plan per area |
| Runner: Orca workers, subagents, or one agent phase by phase (`task-run`) | `task-coordinate` *Runner* | Orca workers when the owner runs Orca |
| Parallel workers at once | a wave is 3–4; more workers finish sooner and merge with more conflicts on shared wiring | 4 |
| Models: opus for spec, design, wiring and concurrency, sonnet for modules and screens, haiku for exact fixes and copy | each phase's `model` (ENG-538) | as listed |
| Tests: fast gates while implementing and one test phase at the end, or tests per phase | ENG-441 | one test phase at the end |
| Merge: one pull request per plan, merged by the owner, or merged by the agent once every gate passes | the end of `task-coordinate` | merged by the owner |
| Language the agent replies in, and the language of the spec | chat vs files | the owner's language in chat, English in files |

Then the agent writes the answers back as one short brief (product line, apps built, MVP, modules
kept, sign-in methods, deploy mode, how the plans are cut and run) and asks for a yes. That brief
becomes the first line of `CLAUDE.md` and the product paragraph of `SUMMARY.md` (§3.3), the *Decisions* of
ACM-1 (§4) and the scope of the first business plan (§5). An answer that changes later is recorded
with `pnpm task decide <plan> "…"`, never only in chat.

Before the first business plan (§5) the agent asks a second, deeper round per area, again only what
the owner has not written down: the main entities and their states, the flows a member goes
through, roles and permissions of staff, what is notified (push, email, realtime), limits and
quotas, and what the admin console must show. The answers become spec rules first (ENG-531), then
the plan.

## 1. Outcome

- A new repo (`acme-platform`, default branch `master`, remote `origin`) with the same stack, layout,
  rules and gates for the apps picked in §0 (all three by default: Rust REST API with axum, utoipa
  and sqlx; Nuxt web app and admin console; Expo app), spec hub, `@repo/core`, `@repo/email`,
  generators, gates and `pnpm task`. An app not built is gone with every script, gate and config
  line that named it.
- Working foundation: member sign-in (email OTP, Google, Apple, Facebook, phone SMS), device
  sessions, consent, account deletion and purge, data export, file uploads to S3, push tokens and
  delivery, transactional and marketing email, the queue with its workers, realtime over one
  WebSocket, i18n EN/VI, Sentry and PostHog, maintenance mode and force update, legal pages, support
  requests, admin console (password + TOTP, RBAC, audit log, admin accounts, settings, legal,
  support, users).
- The demo modules the product does not use are gone, and the rest is renamed: no Boilerplate name,
  rule prefix or task id is left (`pnpm check:strip` passes, ENG-561); every gate is green (§3.11).
- A first plan for the new business in `apps/specs/specs/tasks/` (§5).

The boilerplate is already stripped of the product it was forked from (plan BP-1), so the work here
is smaller: rename, then remove the demo modules by decision. A module is deleted by removing its
crates, its wiring in `crates/app/src/modules` and the adapters other modules wrote to consume it;
the compiler lists what is left (`docs/rust-api-architecture.md`).

## 2. Keep, remove, adapt

**Keep**: generic foundation, rename only. **Demo**: a small working module that shows how a module
is built end to end; the default is in bold. Every row was checked against the code, not the name.
A product that needs the same thing keeps the module and re-specs it; a product that does not
removes it.

### Apps

The three apps share one contract (`apps/rust-api/openapi.yaml`, read by Orval in both clients),
`@repo/core` and the spec. The §0 answer decides which stay, before any module: skip the *Web* or
*Mobile* table below for an app that goes, and drop the modules that served only it.

| App | What depends on it | Without it |
|---|---|---|
| `apps/rust-api` | Both clients: Orval reads `../rust-api/openapi.yaml`, and `core/api` (session refresh, realtime, uploads) is written against its auth, realtime and files contract. The mailer, `packages/email`'s `export:rust` and `check:enums` are API-side | Not a strip: a client-only product points the Orval `input` at the other backend's contract and rewrites `core/api` for it, as its own plan outside this guide. Ask why first: auth, sessions, files and the admin console are most of what this repo saves |
| `apps/web` | The admin console (`/admin`) and the public pages (`terms`, `privacy`, `support`, `unsubscribe`, `maintenance`) live only here. The API links to them through `PUBLIC_WEB_URL`: the admin invite (`admin`), the unsubscribe link (`notifications`), the support queue link (`support`), the appeal links (`moderation`); the app stores ask for a privacy-policy URL | Mobile-only product (**default**): keep `apps/web` for the admin console and the public pages, drop the member area: pages `app/*`, `onboarding`, `sign-in/*`, the middleware `member-auth.global.ts`, the member features (`members`, `onboarding`, `settings`, member `auth` and the demo ones), and trim `MEMBER_TAGS` to what the public pages call (`appconfig`, `support`, `notifications`). Delete `apps/web` whole only when the product has no staff console and hosts its legal and unsubscribe pages elsewhere (`PUBLIC_WEB_URL` points there) |
| `apps/mobile` | Store purchases and push tokens come only from the app | Web-only product: `subscriptions` goes (no store, so nothing paid, SUMMARY.md principle 7); `notifications` keeps marketing email, and push (tokens, delivery, `crates/infra/push`) is trimmed or kept for a later app |

An API-only product (no client) keeps the admin endpoints without a console; ask whether `apps/web`
stays for the admin console alone.

### API modules (`apps/rust-api/crates/modules`)

`crates/app` builds the modules in dependency order and hands each one the ports it consumes
(`docs/rust-api-architecture.md` *Ports and wiring*).

| Module | Decision | What it holds, who reads it |
|---|---|---|
| `files` | Keep | Presign, confirm, attach, release, orphan cleanup. Trim `FileFeatureType` in `@repo/core` and its mirror in `crates/kernel/core` enums to the features left (`SUPPORT_SCREENSHOT` stays). Read by `photos`, `chats`, `support`, `moderation` through `files_port` |
| `appconfig` | Keep | Min app version, maintenance mode, legal documents. `auth` takes its `Legal()` |
| `auth` | Keep | Email OTP, Google / Apple / Facebook, phone OTP (Twilio, stub, or the `email` demo sandbox, ACC-155), device sessions, consent. Consumes ban list, appeals and legal ports: the first two are answered by `moderation` through `crates/app/src/adapters/auth_moderation.rs` (pitfall 1) |
| `support` | Keep | Support requests, screenshots through `files`, admin queue, mails |
| `users` | Keep | Account, identities, email / phone change, delete + purge, data export, locale, last-active, the member directory (`GET /v1/members`), `domain/registry.rs`. Consumes photos, entitlements, admin index and export ports (`adapters/users_*.rs`) |
| `admin` | Keep | Sign-in (password + TOTP), RBAC, admin accounts, audit log. Metrics and the member detail sections come from other modules as ports (`adapters/admin_*.rs`): drop the ones of removed modules |
| `realtime` | Keep | `GET /v1/realtime`. The realtime wiring takes `chats` as an event source: with `chats` removed it drops that source and the event `oneOf` of the operation holds only what is left |
| `notifications` | Keep | Push tokens, push delivery, marketing (consent, campaigns, unsubscribe, SES / SNS events). The push gate reads `chats` and `safety` through their ports |
| `chats` | Demo, **keep while building** | Conversations and messages (no calls, no voice), the `ConversationGate` port that decides who may write to whom, typing and read events |
| `photos` | Demo | A member's photo gallery with limits in `PhotoLimitsDef`; plain uploads use `files` |
| `safety` | Demo | Block and report |
| `moderation` | Demo | Slim: ban list, member actions (warn / suspend / ban / restore), appeals. `auth` reads it for bans |
| `subscriptions` | Demo | Store plumbing only: App Store / Google Play verification, store notifications, entitlements. Real money goes through the app stores (SUMMARY.md principle 7); there is no payment-processor code |

Adapters in `crates/app/src/adapters` follow their modules: one `<consumer>_<provider>.rs` per pair, each
mapping types only. Keep the ones whose provider and consumer both stay.

### Components, common, middleware

| Path | Decision |
|---|---|
| `crates/infra/{audit,cache,events,mailer,observability,pubsub,push,queue,ratelimit,realtime,security,sms,storage}` | Keep |
| `crates/infra/{imageproc,storeverify}` | With `photos` and `subscriptions` (their drivers go with them in `crates/app/src/drivers.rs`) |
| `crates/kernel/*` | Keep; trim the env groups of removed components in `crates/kernel/config` and `.env.example` (ENG-405) |
| `crates/kernel/core` enums and `@repo/core` enums | Keep `auth`, `admin`, `permission`, `rbac`, `role_name`, `support`, `marketing`, `notification`, `file_media` (trim), `member`; remove `chat`, `photo`, `safety`, `moderation`, `subscription` with their modules (ENG-596) |
| `crates/kernel/core` `codes` | Keep the generic and account codes; delete the groups of removed modules together with their `ErrorCode` groups in `@repo/core` (`check:enums` fails if they differ) |

### Database (`apps/rust-api/migrations`, `crates/bins/cli` seed)

Migrations are the baseline plus the migrations after it; the fork may replace them with one new
baseline once, while it has no deployed database (§3.7).

| Tables | Decision |
|---|---|
| `admin_*`, `app_configs`, `legal_documents`, `identities`, `sessions`, `consents`, `files`, `support_requests`, `daily_metrics`, `data_exports`, `users` | Keep |
| `push_tokens`, `notification_preferences`, `marketing_*`, `email_suppressions`, `campaigns`, `campaign_deliveries` | Keep |
| `photos`, `blocks`, `reports`, `moderation_*`, `ban_*`, `store_*`, `entitlements`, `conversations`, `conversation_members`, `messages` | With their module |
| `crates/modules/users/src/domain/registry.rs` | Drop the rows of removed tables (`check:user-data` fails on a listed table that does not exist) |
| `crates/bins/cli/src/seed.rs` | Keep (legal v1, app config, first admin only, ENG-403; there are no sample members) |

### Packages

| Path | Decision |
|---|---|
| `packages/core/src/lib` | Keep `dayjs.ts`, `time.ts`; `text-rules.ts` only with user-written text |
| `packages/core/src/enums`, `constants` | Keep the foundation files; remove the ones of removed modules (`chat`, `photo`, `safety`, `moderation`, `subscription`); trim `AdminMetric`, `rbac` permissions, `error-code` and `analytics-event` to what is left |
| `packages/email/src/templates` | Keep `otp-code`, `admin-invite`, `email-changed-notice`, `data-export-ready`, `support-request-*`, `marketing-campaign`, `sms-sandbox`; `appeal-decided` goes with moderation; rebrand `theme.ts`. Re-run `pnpm --filter @repo/email export:rust` after any change (pitfall 4) |
| `packages/repo-skills` | Keep: `pnpm task`, skills `task-plan`, `task-run`, `task-coordinate`; edit `tasks.config.json` (§3.2) |
| `packages/eslint-config`, `jest-config`, `typescript-config` | Keep |

### Web (`apps/web/app`)

| Path | Decision |
|---|---|
| `core/`, `shared/`, `layouts/`, `middleware/`, `plugins/`, `../server/` | Keep |
| Features `auth`, `legal`, `support`, `marketing`, `settings`, `onboarding`, `members` | Keep |
| Features `admin`, `admin-accounts`, `admin-audit`, `admin-config`, `admin-legal`, `admin-support`, `admin-campaigns`, `admin-users`, `admin-metrics` | Keep; `admin-metrics` and the dashboard read the queues of kept modules |
| `admin-queues`, `admin-ban-list`, page `appeal`, feature `safety`, page `app/safety` | With `moderation` and `safety` |
| `chat`, page `app/chats` | With `chats` |
| `photos`, page `app/gallery` | With `photos` |
| Public pages `index`, `terms`, `privacy`, `support`, `maintenance`, `unsubscribe`, `design-system`, `sign-in/*` | Keep; `community-guidelines` only with user content |
| `core/api/__generated__/{member,admin}/<tag>/` | Generated by Orval from `apps/rust-api/openapi.yaml`; it follows the API modules once the tag lists of `orval.config.ts` are trimmed (§3.8) |

### Mobile (`apps/mobile`)

| Path | Decision |
|---|---|
| `src/core`, `src/shared`, `src/i18n` | Keep; `src/core/brand.ts` is the identity (§3.3) |
| Features `app-status`, `auth`, `legal`, `support`, `settings`, `notifications`, `onboarding`, `home`, `members` | Keep |
| `chat`, routes `chat/`, `(tabs)/chat` | With `chats` |
| `photos`, route `(tabs)/gallery` | With `photos` |
| `safety` | With `safety` |
| `subscriptions`, route `paywall` | With `subscriptions` |
| Native plugins in `app.json` / `app.config.ts` | Drop with their feature: `expo-iap` (subscriptions), `expo-contacts`, `expo-audio` and `expo-video` if present (safety, chats) |

### Tooling, spec, repo

| Path | Decision |
|---|---|
| `scripts/gen`, `scripts/check-*.mjs`, `scripts/lint-spec.mjs`, `scripts/setup.mjs`, `scripts/worker-sync.sh`, `scripts/e2e-web` | Keep; the generator samples name kept modules |
| `scripts/strip-terms.mjs` (term list of `pnpm check:strip`) | Edit to the decisions before the strip (§3.5); when the strip is done, rewrite it for the new product, for the next fork |
| `apps/rust-api/tools/*`, `apps/rust-api/scripts/test-stack.sh` | Keep; rename the test stack's containers and ports if the original runs on the same machine (pitfall 5) |
| `apps/specs` (spec hub, `/tasks` board) | Keep |
| Spec `engineering.md`, `app-settings.md`, `web-shell.md`, `accounts.md`, `admin.md`, `notifications.md`, `web.md` | Keep; adapt examples and screens |
| Spec `chat`, `photos`, `safety`, `moderation`, `subscriptions` `.md` | Keep with the module; remove the file with a removed module |
| Spec `_index.md` | Rewrite product, glossary, principles, constants, module map; keep *Spec conventions* |
| `apps/specs/specs/tasks/bp-*` | Remove (old plans) |
| `mockups/boilerplate-redesign.html`, `docs/design-guidelines.md` palette | Replace with the new design |
| `apps/rust-api` | Keep; rename the `rb_` crate prefix (ENG-595) in one commit (`docs/rust-api-architecture.md`) |
| `.github/workflows/api-image.yml`, `apps/rust-api/Dockerfile`, `docker-compose.*`, `.env*.example` | Keep, rename |

## 3. Procedure

Run the steps in order; each ends with its gate. Steps 3.1–3.5 are done by hand on `master`, before
the plan; steps 3.6–3.11 are the phases of the clone plan (§4), on its plan branch. The product line
of `CLAUDE.md` and `SUMMARY.md` changes in 3.3, on `master`, before any agent works the plan
(ENG-564). A fork that builds every app and keeps every demo module skips 3.6–3.10 and does 3.1–3.4,
3.11 and §5.

### 3.1 Clone

Fresh history (default):

```sh
git clone --depth 1 https://github.com/dongnguyenvie/go-ts-boilerplate.git acme-platform
cd acme-platform && git rev-parse --short HEAD     # note the source commit
rm -rf .git && git init -b master && git add -A && git commit -m "chore: start from go-ts-boilerplate <sha>"
gh repo create <owner>/acme-platform --private --source . --remote origin --push
```

Keep history instead when you want to cherry-pick later foundation fixes from this repo:
`git clone` without `--depth`, `git remote rename origin upstream`, then the same `gh repo create`.
Both worker modes assume `origin` and `master` (ENG-560): solo workers sync to `master` with
`scripts/worker-sync.sh` (ENG-537); the strip itself runs in the coordinated mode, on a plan branch
(§4).

### 3.2 Task system

1. `packages/repo-skills/tasks.config.json`: `prefix` → `ACM`; review `areas` (keep `test`),
   `agentGuide`, `commitFormat`, `fastChecks`, `defaultBranch` and `worktreeSetup` for the new repo;
   keep `tasksDir`, `models`, `syncCommand`. Worktrees go to the gitignored `.worktrees/` unless
   `worktreeDir` says otherwise.
2. `rm -rf apps/specs/specs/tasks/bp-*`; replace the `bp-` / `BP-` examples in
   `apps/specs/specs/tasks/_index.md`, `CLAUDE.md`, `docs/workflow.md`, ENG-533 and ENG-538.
3. `pnpm install && pnpm skills:link`.

Gate: `pnpm task check`, `pnpm task list` (empty board).

### 3.3 Rename

| What | Where |
|---|---|
| Root package | `package.json` `name`, `description`, `author` |
| Spec folder | `git mv apps/specs/specs/boilerplate apps/specs/specs/acme`, then the path everywhere (below) |
| Agent and product docs | `CLAUDE.md`, `AGENTS.md`, `apps/*/CLAUDE.md`, `SUMMARY.md`, `README.md`, `docs/*.md`, `apps/specs/specs/_index.md` |
| Containers and DB | `docker-compose.dev.yml` (`container_name`, `POSTGRES_DB`, bucket), `docker-compose.full-dev-deploy.yaml` (image, DB, network), `apps/rust-api/Dockerfile` header comments |
| Env examples | `apps/rust-api/.env.example` (`DATABASE_URL`, `S3_BUCKET`, `MAIL_FROM`, `MARKETING_MAIL_FROM`, `SUPPORT_INBOX_EMAIL`), `apps/web/.env.example` (`SENTRY_PROJECT`), `apps/mobile/.env*.example`, `.env.deploy.example` |
| API identity | the same defaults in `crates/kernel/config`, the OpenAPI title and the `service` of `/healthz` (`crates/app`), the WebSocket subprotocol `app.realtime.v1` in `crates/infra/realtime`, `apps/web/app/core/api/realtime.ts` and `REALTIME_PROTOCOL` in `apps/mobile/src/core/brand.ts` (change all three together). |
| Mobile identity | `app.json` (`name`, `slug`, `owner`, `scheme`, bundle id, package, colours, `extra.eas.projectId` → new EAS project), `eas.json` (API URLs), `src/core/brand.ts` (scheme, app id `com.example.boilerplate`, storage prefix `app.`), `src/shared/theme/colors.ts`; icons with `pnpm --filter mobile brand:assets` |
| Web identity | `i18n/locales/{en,vi}.json` `brand.name`, `app/assets/css/main.css` tokens |
| Email | `packages/email/src/theme.ts`, footer and copy in `templates/`, then `pnpm --filter @repo/email export:rust` |
| CI | `.github/workflows/api-image.yml` image name |
| Accounts | New Sentry and PostHog projects, Google / Apple / Facebook client ids, Twilio, S3 bucket, SMTP / SES, store accounts: values in the `.env` files, never in code (ENG-73..78) |
| Demo deployment | A demo (`NODE_ENV=production`, `APP_ENV=staging`, SMTP = a shared Mailpit) turns on `SMS_PROVIDER=email` so phone sign-in works without Twilio (ACC-155), and sets `NUXT_PUBLIC_DEMO_INBOX_URL` / `EXPO_PUBLIC_DEMO_INBOX_URL` for the code hint (ACC-160) |

```sh
git grep -l 'specs/boilerplate' | xargs perl -pi -e 's#specs/boilerplate#specs/acme#g'
pnpm check:strip --group names        # rename what is left by hand (ENG-561)
```

The perl line also moves `SPEC_DIR` in `scripts/lint-spec.mjs` and the spec links
(`/specs/boilerplate/...`). Containers keep fixed names and host ports: if the boilerplate's dev
stack runs on the same machine, rename them and change the ports.

The product, not only the name, changes here, on `master` (ENG-564): the product line of `CLAUDE.md`
and the product paragraph of `SUMMARY.md` say what Acme is in a line or two, plus "being stripped to
the foundation: ACM-1". Agents read `master`'s `CLAUDE.md` every session. The full `SUMMARY.md`
waits for §5.

Gate: `pnpm lint:names`, `pnpm lint:spec`, `pnpm check:docs`, `pnpm format:check`.

### 3.4 Setup, then prove the clone works

Toolchain: Node 24.22 (`.nvmrc`), pnpm 10, Rust stable (`apps/rust-api/rust-toolchain.toml`), Docker.

```sh
pnpm run setup        # env files, dev containers, install, pnpm generate, sqlx migrations, seed
pnpm typecheck:all    # includes pnpm check:rust
```

Commit (`chore: rename to Acme`) and push. Every later failure is then the strip's, not the clone's.

### 3.5 Plan the strip

Write the demo-module decisions (§2), as the owner answered them in §0 round 2, into the plan, then
create the phases: §4. Edit `scripts/strip-terms.mjs` to the same decisions (drop the terms and rule
prefixes of every module you keep) and run `pnpm check:strip` once: the hit count per group is the
strip's baseline (ENG-561). The baseline of the unedited list is in the notes of ticket BP-1.30.
Commit the plan and the term list alone and push them before any code (ENG-539).

### 3.6 API: remove the demo modules

The compiler finds what is left, so the order is: cut the leaf modules, check, follow the errors.
Start with the modules nothing else consumes (`chats`, then `moderation`, `safety`,
`subscriptions`, `photos` as decided):

1. Delete `crates/modules/<m>/` and `crates/modules/<m>_port/` for every removed module, with the
   workspace `Cargo.toml` members and `[workspace.dependencies]` lines that named them.
2. `crates/app/src/modules/`: drop the module's wiring and the provider fields of the consumers that
   took its port (and the `admin` metric and section sources and the `realtime` event sources). This
   is the one module list; `cargo check --workspace` names every call site left.
3. `crates/app/src/adapters/<consumer>_<provider>.rs`: delete the adapters of removed modules; adapt
   the ones whose consumer stays (the `users` export and the admin member index). Bind the ports of
   kept consumers whose provider is gone to a no-op adapter (pitfall 1).
4. `crates/modules/users/src/domain/registry.rs`: drop the rows of the removed tables; the kept
   modules lose the job handlers, listeners and schedules of removed topics.
5. Infra crates that served only removed modules (`imageproc`, `storeverify`): delete them, their
   wiring in `crates/app` and their env groups in `crates/kernel/config` and `.env.example`.
6. `crates/kernel/core` enums and `codes` together with `packages/core` (enums, constants,
   `ErrorCode` groups): `pnpm --filter rust-api check:enums` must pass (ENG-596).
7. Migrations: §3.7.
8. Citations, right away (ENG-562): `pnpm check:strip --group prefixes apps/rust-api packages` prints
   every code comment still citing a removed rule prefix, and `pnpm lint:spec` lists the undefined
   IDs cited in code once the spec phase is merged (pitfall 11). Fix them in this phase.
9. Kept-module tests, last (ENG-563): `pnpm --filter rust-api test` once. `cargo check --all-targets`
   (part of `typecheck`) compiles the tests, but a fake of a removed port, a seed value or an enum
   value fails only at run time. In `crates/app/src/testutil.rs` and `crates/kernel/testkit`, delete
   the builders and the suites of removed modules; booting the app, the clients, accounts and the
   per-suite reset stay (ENG-565, ENG-566).

Gate: `pnpm generate` (core and email builds, the template export, `openapi.yaml`, both Orval
outputs), `pnpm check:rust`, `pnpm check:strip apps/rust-api` (every hit removed or moved to `ALLOW` with a
reason), and step 9.

The client gates go red in this phase and stay red until the web and mobile phases are merged
(ENG-564): `openapi.yaml` no longer has the tags and models their `orval.config.ts` and imports
name, so `pnpm check:api:web`, `pnpm check:api:mobile`, both `api:generate`, `pnpm --filter web
check-types`, `pnpm --filter mobile typecheck` and `pnpm typecheck:all` fail on the plan branch.
That is expected; the plan branch reaches `master` only through its pull request (§4).

### 3.7 Database: one new baseline

There is no deployed database yet, so the old baseline is replaced, not migrated (ENG-400 keeps one
`baseline` for the final schema). Do it **once**, in the API phase (ENG-563). From then on every
schema change is a new migration (`pnpm gen rust:migration <module> <what_snake>`), never a second
regeneration: other branches and every developer database already hold the new baseline.

1. Fold the baseline and the migrations after it into one `migrations/<YYYYMMDDHHMMSS>_baseline.sql`
   with the tables of the kept modules only and the hand-written CHECKs (ENG-401); rewrite the
   header comment (sqlx migrations are forward-only SQL, ENG-400).
2. Start from empty databases: `docker compose -f docker-compose.dev.yml down -v &&
   docker compose -f docker-compose.dev.yml up -d`, then `pnpm --filter rust-api db:migrate` and
   `pnpm --filter rust-api seed`. `down -v` empties the local volumes (dev data only).

Update ENG-401's list. Gate: `pnpm --filter rust-api check:migrations`, `pnpm --filter rust-api
check:user-data`, and a clean `db:migrate` + `seed` on the empty database.

### 3.8 API contract and the Orval outputs

The clients are generated from the contract, so nothing is deleted by hand under `__generated__`
(gitignored, ENG-545):

1. `pnpm --filter rust-api openapi` writes `apps/rust-api/openapi.yaml` from the stripped API.
2. `apps/web/orval.config.ts` (`MEMBER_TAGS`, `ADMIN_TAGS`) and `apps/mobile/orval.config.ts`: drop
   the tags of removed modules. `pnpm check:api:web` / `pnpm check:api:mobile` also fail on a
   generated tag no feature uses.
3. `pnpm --filter web api:generate` and `pnpm --filter mobile api:generate` (both are part of
   `pnpm generate`).

Gate: the client gates stay red until §3.9 removes the code that imported the removed tags.

### 3.9 Web and mobile

- Create the landing first if the demo's home goes: web `pnpm gen:page app/home --layout app --title "Home"`;
  mobile `pnpm gen mobile:feature home`, `pnpm gen mobile:screen "(tabs)/home" --feature home`, then
  the tab in `app/(tabs)/_layout.tsx`.
- Delete the removed features, pages and views (web) and features and routes (mobile); trim the
  shell nav, `ROUTES` / `routes`, `ADMIN_NAV`, `nuxt.config.ts` `i18n.pages`. The composables and
  hooks of removed features go with them; the generated tags they used are already gone (§3.8).
- Realtime: the event handlers in `core/api/realtime.ts` and the feature hooks that subscribe to the
  chat events go too when `chats` goes.
- i18n: web namespaces in `i18n/locales/{en,vi}.json` of the removed features; mobile
  `src/features/<x>/i18n` goes with the feature (ENG-84..88, ENG-111..113).
- Mobile: drop the native plugins and their `PERMISSION_OPTIONS` in `app.config.ts`, remove the
  dependencies by name; a native change means a dev client rebuild (`pnpm --filter mobile ios`,
  ENG-535).

Gate, per app (ENG-564):

- Web: `pnpm --filter web check-types` (runs `check:api:web` and `check:web-structure` first),
  `pnpm check:deps`, `pnpm check:errors`, `pnpm check:i18n`, `pnpm lint:names`,
  `pnpm check:strip apps/web`.
- Mobile: `pnpm --filter mobile typecheck`, `pnpm check:api:mobile`,
  `pnpm --filter mobile check:structure`, `pnpm --filter mobile lint:unused`, `pnpm check:i18n`,
  `pnpm lint:names`, `pnpm check:strip apps/mobile`. The structure check and `lint:unused` (knip)
  find the files, exports and dependencies a deleted feature left behind; a typecheck does not.

#### An app not built

An app the owner did not pick in §0 (`apps/web` or `apps/mobile`; for `apps/rust-api` see §2 *Apps*) is
deleted whole in its phase, instead of the strip above:

1. `git rm -r apps/<app>`, then `pnpm install` to rewrite the lockfile (no other dependency change,
   ENG-534). Its `CLAUDE.md` and `.env.example` go with the folder.
2. Root `package.json`: drop its steps from `generate`, `typecheck:all`, `check:i18n`, its
   `check:api:<app>` and `gates:<app>`; with `apps/web` also `check:deps`, `check:errors`,
   `check:web-structure`, `e2e:web` and the `scripts/check-web-*.mjs` and `scripts/e2e-web/` they run.
3. Generators: `scripts/gen/targets/<app>.mjs`, its targets in `scripts/gen/index.mjs` and its
   sample rows in `scripts/gen/check.mjs`.
4. Repo config: its env pair in `scripts/setup.mjs`, its entries in `.ls-lint.yml`, `.gitignore`
   and `.prettierignore`, its paths in `scripts/strip-terms.mjs`, its area and gate in
   `packages/repo-skills/tasks.config.json`. Keep the `react` overrides of `pnpm-workspace.yaml`
   (`@repo/email` renders with React) and fix their comment.
5. Spec and docs: with `apps/web`, `web.md` and `web-shell.md` go; with `apps/mobile`, the
   app-only rules in the kept files are withdrawn (§3.11). `docs/<app>-architecture.md`, the app
   row of the root `CLAUDE.md`, `docs/codebase-summary.md`, `README.md`, the comment in
   `crates/kernel/http`.

Gate: `git grep -n -e 'apps/<app>' -e 'filter <app>'` prints nothing, then
`pnpm check:lockfile`, `pnpm typecheck:all`, `pnpm gen:check`, `pnpm lint:names`, `pnpm check:docs`,
`pnpm task check`.

### 3.10 Email, seeds, smoke, generators

- Remove email templates of removed modules from `packages/email/src/templates`, their exports and
  the Rust side that sends them (the template names are strings in the modules' `app/` code); rebrand; then
  `pnpm --filter @repo/email export:rust` (pitfall 4).
- `scripts/e2e-web/smoke.mjs`: the SQL that skips onboarding sets `users` columns (pitfall 8).
- `scripts/gen/check.mjs` and the `example:` strings in `scripts/gen/index.mjs` (pitfall 7).

Gate: `pnpm --filter @repo/email check-types`, `pnpm gen:check`,
`pnpm check:strip packages/email scripts apps/rust-api/crates/bins`.

### 3.11 Spec and docs

- Spec (ENG-562): delete only the files of removed modules; the file of every kept module stays.
  Rewrite `_index.md` (product placeholder until §5; the spec map is built from the `prefixes`
  front-matter of the files that stay, so deleting a file drops its prefix, ENG-92, ENG-541). In a
  kept file, prune by withdrawing: a cut rule keeps its row as `| SUB-19 | (withdrawn) |`
  (`_index.md` *Spec conventions*), so code that still cites it resolves and no later rule reuses the
  ID (`pnpm lint:spec` fails on a stub rewritten with new text, ENG-540); kept rules keep their IDs.
  New rules take the next free number above the stubs.
- Docs: worked examples in `docs/rust-api-architecture.md` (the `chats` module), `web-architecture.md`,
  `mobile-architecture.md`, the module list of `docs/codebase-summary.md`, the app rows of the root
  `CLAUDE.md`, `apps/rust-api/README.md`, package READMEs, `SUMMARY.md`. Keep this guide until the strip is
  done (the phases cite it), then rewrite it for the next fork or delete it.

Gate: `pnpm lint:spec`, `pnpm check:docs`, `pnpm check:strip apps/specs docs`, then the full set:
`pnpm format && pnpm format:check`, `pnpm typecheck:all`, `pnpm lint:names`, `pnpm check:i18n`,
`pnpm task check`, `pnpm check:strip`.

### Pitfalls found in the code

| # | Pitfall | Fix |
|---|---|---|
| 1 | A consumer interface whose provider module is gone still has a field in the module's `Providers`; the wiring in `crates/app` stops the boot naming the missing port (and `rb_bin_cli openapi` with it). The `auth` ports for ban list, appeals and legal are the case: `moderation` answers the first two (`crates/app/src/adapters/auth_moderation.rs`); `users` consumes entitlements, photos and the admin index | Bind a no-op adapter in `crates/app/src/adapters` that answers the neutral value (not banned, no appeal offer, free tier, no photos) with a `// TODO(<task id>)`, or keep a slim `moderation` (ENG-570); boot the API and the worker in the test phase |
| 2 | `users` export sources (the `users_*` adapters), the admin member index and detail sections, and the `AdminMetric` sources read tables of other modules | They fail to build once the module is gone; adapt user detail, the export and `AdminMetric` (keep the sources of kept modules only) |
| 3 | `notifications` reads `chats` and `safety` through their ports for the push gate | Remove the port with the module, or bind a no-op |
| 4 | The mailer embeds the `packages/email` templates exported to `crates/infra/mailer/templates/gen` (gitignored) at build time (ENG-601): after deleting or renaming a template, a stale or empty `gen/` builds a binary that refuses to boot, naming the templates a module sends that are missing, while `cargo check` still passes (with a build warning) | `pnpm --filter @repo/email export:rust` after every template change, then rebuild; `pnpm generate` runs it; a fresh worktree needs `pnpm generate` before any HTTP test; drop the template from the module's `mail_templates` with the template |
| 5 | `apps/rust-api/scripts/test-stack.sh` starts its test containers on fixed host ports (`RB_STACK_*` variables, defaults near 554xx) | Rename the containers and ports in the fork if two stacks run on one machine; the tests stay out of `typecheck:all` (ENG-441) |
| 6 | Two Rust types with the same OpenAPI schema name collide in the generated contract: `pnpm --filter rust-api openapi` and `check:schema-names` report them. Orval also emits a duplicate when a query parameter and a schema property share an enum name (patched by `fixSpec` in `apps/web/orval.config.ts`) | Give one of the two types a distinct schema name; keep the `fixSpec` patch or fix the names |
| 7 | `scripts/gen/check.mjs` and `scripts/gen/index.mjs` use kept modules for their samples | Point the samples at a module that stays (`users`, `support`); keep the `// gen:store` / `// gen:operations` / `// gen:jobs` markers in any module you want to generate into |
| 8 | `scripts/e2e-web/smoke.mjs` sets the member ACTIVE in SQL (`psql` on the PATH, the API env exported) | Write the `users` columns the fork has |
| 9 | Sign-up creates the member as `ONBOARDING` (`auth` module `app/` code); the clients route on it (web `features/auth/auth-redirect.ts`, mobile `features/auth/hooks/use-auth-route.ts`), marketing audiences filter on it | Keep a minimal onboarding (name) that sets `ACTIVE`, or create members `ACTIVE` and drop the routing |
| 10 | `pnpm lint:spec` knows only the prefixes the spec files declare (ENG-92, ENG-541): once a removed module's file is gone, code citing its prefix is no longer an "undefined ID" | `pnpm check:strip --group prefixes` finds those citations |
| 11 | The realtime events of removed modules are a `oneOf` on `GET /v1/realtime` that Orval turns into client types; `realtime.New(d, ch)` lists `chats` as a source | Drop the source in the `crates/app` realtime wiring; the web and mobile realtime handlers that matched on the removed `type`s fail typecheck after `api:generate` |

## 4. The clone as a task plan

After §3.5, in the new repo (prefix `ACM`, empty board, so the plan is `ACM-1`):

```sh
pnpm task new "Strip the demo to the foundation" --slug foundation-strip --priority P0
# edit plan.md: the §0 brief, the demo-module decisions of §2 (§0 round 2) and a link to docs/new-project.md
pnpm task phase ACM-1 "Spec: foundation spec, demo specs out" --area spec --model opus --brainstorm no
pnpm task phase ACM-1 "API: strip to the foundation, new baseline" --area api --model opus --brainstorm no
pnpm task phase ACM-1 "Web: demo out, home page, admin trimmed" --area web --model sonnet --brainstorm no --blocked-by ACM-1.2
pnpm task phase ACM-1 "Mobile: demo out, native plugins trimmed" --area mobile --model sonnet --brainstorm no --blocked-by ACM-1.2
pnpm task phase ACM-1 "Email, seeds, e2e smoke, gen:check samples" --area infra --model sonnet --brainstorm no --blocked-by ACM-1.2
pnpm task phase ACM-1 "Docs and agent guides" --area docs --model sonnet --brainstorm no --blocked-by ACM-1.1,ACM-1.3,ACM-1.4,ACM-1.5
pnpm task phase ACM-1 "Tests: foundation boots and passes" --area test --model sonnet --brainstorm no --blocked-by ACM-1.1,ACM-1.2,ACM-1.3,ACM-1.4,ACM-1.5,ACM-1.6
pnpm task check && git add apps/specs/specs/tasks && git commit -m "tasks: ACM-1 strip the demo to the foundation" && git push
```

Write each phase's *Gates* from this table (the template only names the generic fast checks):

| Phase | Steps (this guide) | Gates |
|---|---|---|
| ACM-1.1 spec | §3.11 spec part | `pnpm lint:spec`, `pnpm check:strip apps/specs` |
| ACM-1.2 api | §3.6 (steps 1–9), §3.7 | §3.6 gate (with `pnpm --filter rust-api test` once, ENG-563), §3.7 gate |
| ACM-1.3 web | §3.8 (web `orval.config.ts`), §3.9 for web | §3.9 web gate |
| ACM-1.4 mobile | §3.8 (mobile `orval.config.ts`), §3.9 for mobile | §3.9 mobile gate |
| ACM-1.5 infra | §3.10 | §3.10 gate |
| ACM-1.6 docs | §3.11 docs part | `pnpm check:docs`, `pnpm check:strip docs` |
| ACM-1.7 test | `pnpm verify`, `pnpm gen:check`, `pnpm e2e:web`; boot `pnpm --filter rust-api dev` and the worker (`cargo run -p rb_bin_worker` in `apps/rust-api`) | each bug: `pnpm task fix ACM-1.7 "<wrong behaviour>" --area <area>` |

An app not built (§0) changes its phase, not the plan's shape: the mobile phase becomes "Mobile:
remove the app" and the web phase "Web: remove the app", both on §3.9 *An app not built* and its
gate. A mobile-only product that keeps the admin console has "Web: member area out" instead (§2
*Apps*, the §3.9 web gate). The API phase then
also drops the modules that served only that app.

The strip goes by layer, not by vertical (ENG-564). The API is one phase on purpose: removing a
module breaks the kept modules that read it, so no slice of the strip passes the API gate alone, and
the phase owns the shared wiring (`crates/app/src/modules`, the `adapters/` files,
`@repo/core`, the `users` registry) that parallel workers must not race on (ENG-537). The price is
the window of §3.6: from the API phase until web and mobile are merged, the client gates are red on
the plan branch. Spec runs beside the API; web, mobile and infra run in parallel once the schema is
final.

Run the plan with the `task-coordinate` skill ("run ACM-1"), in the coordinated mode of ENG-560:

- The plan branch: `git switch -c plan/acm-1` from `master`, after the plan commit is pushed.
- Per phase: `pnpm task worktree ACM-1.2 --setup --start` (branch `task/acm-1-2` from the plan
  branch), the brief from `pnpm task prompt ACM-1.2`. The worker commits on its branch and never
  pushes, never runs `scripts/worker-sync.sh`. To take newer work from the plan it runs
  `git merge plan/acm-1` (`git merge origin/plan/acm-1` when the plan branch is pushed), never
  `git rebase`.
- The coordinator merges each phase branch into `plan/acm-1` with `--no-ff`, runs the after-wave
  gates and `pnpm check:strip` on the wave's paths, and finishes with one pull request to
  `master`. Nothing reaches `master` before it.

## 5. Then the new business

0. **Ask**: the second intake round of §0 for the area (entities, flows, roles, notifications,
   limits, admin); nothing is specified on a guess.
1. **Product**: write `SUMMARY.md` (what, MVP features, decisions) and the spec in
   `apps/specs/specs/acme/`: product, glossary, principles, one file per area that declares its rule
   prefix and what it covers in its front-matter (`prefixes`, `covers`), which is its spec-map row,
   so parallel spec phases never edit a shared table (ENG-531, ENG-92, ENG-541).
2. **Plan**: the `task-plan` skill per feature or area ("plan <feature>"): a plan, worker-sized
   phases with `area`, `model`, `brainstorm`, one test phase last (ENG-538, ENG-539, ENG-441), cut
   and run the way the owner chose in §0 round 3.
3. **Build**: every module, operation, job, event, port, page, feature, screen, document and core
   enum starts from `pnpm gen <target>` (ENG-510); `pnpm gen --help` lists them.
4. **Run**: the `task-run` skill for one phase, `task-coordinate` for a whole plan; one integration
   branch and one PR per plan.
5. **Reuse**: a removed demo module is a reference, not a dependency. With history kept, read it with
   `git show upstream/master:<path>`; port it only after its rules are in the new spec.

## 6. Checklist

```sh
pnpm check:strip            # every group, the whole repo (ENG-561)
pnpm check:strip --all      # every hit, not the first 40 per group
```

The term list is `scripts/strip-terms.mjs`, edited to the decisions in §3.5. In this repo it lists
the Boilerplate itself and its demo modules, so it fails here by design:

| Group | Finds | Fails |
|---|---|---|
| `names` | `go-ts-boilerplate`, `com.example.boilerplate`, `specs/boilerplate`, `BP-` task ids, in contents and paths | yes |
| `prefixes` | rule prefixes `CHA`, `PHO`, `SAF`, `MOD`, `SUB` cited in `apps`, `packages`, `scripts` | yes |
| `terms` | the demo modules' vocabulary, as words or identifier parts (`gallery` hits `GalleryGrid`, `GALLERY_LIMIT`) | yes |
| `review` | generic words other products also use (`demo`, `sandbox`, `safety`, `reports`) | no, review every hit |

A hit that is reviewed and stays goes into `ALLOW` with its reason. A term is dropped only when the
fork keeps the module it names (§3.5), never to silence a hit.

- [ ] `ls apps` lists only the apps picked in §0 (and `specs`); no script, gate or config names a
      removed one.
- [ ] `pnpm check:strip` passes; every hit of the `review` group is reviewed.
- [ ] `ls apps/rust-api/crates/modules` lists only kept modules, and `crates/app` builds exactly those.
- [ ] `apps/rust-api/migrations` holds one new `baseline` (and only new migrations after it, ENG-563);
      `pnpm --filter rust-api check:migrations` and `check:user-data` pass on it.
- [ ] `pnpm gates:rust` passes (fmt, clippy, check, structure, names, format) and so do `check:enums`,
      `check:schema-names`, `check:user-data` and `check:migrations`.
- [ ] `pnpm format:check`, `pnpm typecheck:all`, `pnpm lint:names`, `pnpm check:i18n`,
      `pnpm lint:spec`, `pnpm check:docs`, `pnpm task check`, `pnpm gen:check` pass.
- [ ] `pnpm verify`, `pnpm --filter rust-api test` (the strip's final gate, ENG-565) and
      `pnpm e2e:web` pass; the API and the worker boot.
- [ ] With `apps/mobile` kept: the dev client is rebuilt; icons regenerated; new bundle id, scheme and EAS project.
- [ ] New Sentry, PostHog, OAuth, Twilio, S3, mail and store accounts in the `.env` files.
- [ ] `SUMMARY.md`, the spec `_index.md`, `CLAUDE.md` and `README.md` describe Acme.
- [ ] `apps/specs/specs/tasks/` holds only `acm-*` plans; `mockups/` holds the new design.
