# Codebase summary

Entry point for finding your way around the Boilerplate monorepo. Product scope is in
[`SUMMARY.md`](../SUMMARY.md); the agent entry point is [`CLAUDE.md`](../CLAUDE.md); setup and
dev commands are in [`README.md`](../README.md).

## Layout

| Path | What | Read first |
|---|---|---|
| `apps/rust-api` | Rust REST API (OpenAPI 3.1), port 7001: Cargo workspace (axum + utoipa + sqlx) with kernel, infra components and one crate per module | [rust-api-architecture.md](rust-api-architecture.md), `apps/rust-api/CLAUDE.md`, `crates/modules/appconfig` |
| `apps/web` | Nuxt 4 + shadcn-vue + Tailwind: web app (home, members, chat, photos, profile), public legal pages, admin console under `/admin`, port 3001 | [web-architecture.md](web-architecture.md), `app/features/settings`, `app/core/api` |
| `apps/mobile` | Expo + Expo Router + NativeWind + React Native Reusables | [mobile-architecture.md](mobile-architecture.md) (same `features` / `shared` / `core` layout as web, `core/api` = the Orval service layer), `src/features/settings`, `app/settings` |
| `apps/specs` | Spec hub (markdown served by Vite), port 3002 | `specs/boilerplate/_index.md` |
| `packages/core` | Enums, constants and helpers shared by web, mobile and email (the Rust API mirrors the enums and error codes it uses) | `src/index.ts`, `README.md` |
| `packages/email` | Transactional email templates (React Email); renders, never sends | `README.md` |
| `packages/repo-skills` | `pnpm task` (tasks as markdown in `apps/specs/specs/tasks/`), task templates, agent skills `task-plan` / `task-run` / `task-coordinate` | `README.md` |
| `packages/eslint-config`, `jest-config`, `typescript-config` | Shared tooling config | |
| `scripts/` | `gen/` (generators), `check-*.mjs` (gates; `check-strip.mjs` with `strip-terms.mjs` is the fork tool of `new-project.md`), `lint-spec.mjs`, `setup.mjs`, `worker-sync.sh` | [workflow.md](workflow.md) |
| `mockups/` | `boilerplate-redesign.html`, the visual reference for web and mobile | [design-guidelines.md](design-guidelines.md) |

## API modules

`apps/rust-api/crates/modules/<name>` holds one domain module each: `admin`, `appconfig`, `auth`, `chats`,
`files`, `moderation`, `notifications`, `photos`, `realtime`,
`safety`, `subscriptions`, `support`, `users` (ENG-580). Infrastructure is not a module:
`infra/<x>` (cache, queue and pubsub with memory and Redis drivers, the events outbox, realtime hub, mailer, push, uploads, ...) and `kernel/*` never import a module (ENG-581).
`crates/app/src/modules/mod.rs` is the one list that builds the modules and wires the traits they
consume (ENG-583, ENG-584); `DEPLOY_MODE` single or cluster picks one process or `bins/api --worker=false` beside `bins/worker` on Redis (ENG-584). Tables are in `apps/rust-api/migrations/` (sqlx SQL, ENG-400), the row types in each
module's `domain/`.

## Rust API crates

`apps/rust-api/crates/`: `bins/{api,worker,cli}`, `kernel/{core,config,db,http,platform,testkit}`,
`infra/<component>` (cache, pubsub, ratelimit, queue, events, mailer, sms, push, storage,
imageproc, security, audit, observability, realtime), `modules/<m>` and `modules/<m>_port`, and
`app` (wiring: `modules/mod.rs` is the one module list, `adapters/` joins ports) (ENG-580,
ENG-584). The API writes the contract and owns the schema (ENG-592, ENG-593).

## What to read for what

| Question | Read |
|---|---|
| What are we building, what is MVP | [`SUMMARY.md`](../SUMMARY.md) |
| Exact business rules of a feature | `apps/specs/specs/boilerplate/` (start at `_index.md`) |
| Engineering rules with IDs | `apps/specs/specs/boilerplate/engineering.md`, topic index in [`code-standards.md`](code-standards.md) |
| Where code goes in an app, and why | [`rust-api-architecture.md`](rust-api-architecture.md), [`web-architecture.md`](web-architecture.md), [`mobile-architecture.md`](mobile-architecture.md) |
| Adding an API module | [`rust-api-architecture.md`](rust-api-architecture.md) *Add a module* |
| How to start a task, gates, commits, dependencies | [`workflow.md`](workflow.md) |
| Web theming and design tokens | [`design-guidelines.md`](design-guidelines.md) |
| Open tasks, planning a feature, working a ticket | `apps/specs/specs/tasks/`, `pnpm task list`, `/tasks` in the spec hub, [`workflow.md`](workflow.md) §2 |
| Working as one of several workers: solo (syncing to `master`) or on a coordinated plan branch | [`workflow.md`](workflow.md) *Sync with other workers*, `scripts/worker-sync.sh` |
| Starting a new project from this repo (clone, strip the business, rename, first plan) | [`new-project.md`](new-project.md), `pnpm check:strip` |
