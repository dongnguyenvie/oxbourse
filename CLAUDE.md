# Oxbourse monorepo

Oxbourse: open-source (Apache-2.0) self-hostable crypto exchange in Rust + TypeScript (binary options MVP, spot CLOB, USDT-M perps, copy trading, on one double-entry ledger; EVM Sepolia only); built on the boilerplate foundation (auth, realtime, files, notifications, admin console), being stripped by plan OXB-1 (demo modules and apps/mobile go). The API and engines are Rust (`apps/rust-api`); exchange spec starts at `apps/specs/specs/oxbourse/exchange.md`, no-secrets rules SEC-1..10. Product scope and business-logic principles: `SUMMARY.md`. Business spec:
`apps/specs/specs/oxbourse/` (start at `_index.md`); engineering rules (`ENG-<n>`):
`apps/specs/specs/oxbourse/engineering.md`. Tasks: in the repo, `apps/specs/specs/tasks/`
(`pnpm task`, board at `/tasks` in the spec hub, ENG-538); plan with the `task-plan` skill, work a
ticket with `task-run`, run a whole plan with workers (a worktree per phase) with `task-coordinate`.

Everything in this repo is Boilerplate. Its infrastructure (auth, components, queues, tooling) began
as a fork of an unrelated codebase whose domain was removed, and its API moved from NestJS +
GraphQL to Go + REST and then to Rust + REST (the Go API is removed); do not bring code from outside the Boilerplate spec back in. Real money goes through the app stores (SUMMARY.md principle 7), so there is no
payment-processor code.

## Apps

| Path | What | Read |
|---|---|---|
| `apps/rust-api` | Rust REST API (Cargo workspace: axum + utoipa + sqlx, OpenAPI 3.1), Postgres, in-process queue and realtime hub, port 7001; it writes the contract (`apps/rust-api/openapi.yaml`) and owns the schema (`apps/rust-api/migrations`) | `apps/rust-api/CLAUDE.md`, `docs/rust-api-architecture.md` |
| `apps/web` | Nuxt 4 + shadcn-vue + Tailwind + Orval service layer: web app (home, members, chat, photos, profile), public legal pages, admin console, port 3001 | `apps/web/CLAUDE.md`, `docs/web-architecture.md` |
| `apps/mobile` | Expo SDK 58 + Expo Router + NativeWind + React Native Reusables + Orval service layer | `apps/mobile/CLAUDE.md`, `docs/mobile-architecture.md` |
| `apps/specs` | Spec hub (markdown), port 3002 | `apps/specs/README.md` |
| `packages/core` | Enums, constants and helpers shared by api, web and mobile (ENG-104, ENG-130) | `packages/core/README.md` |
| `packages/email` | Transactional email templates (React Email) | `packages/email/README.md` |
| `packages/repo-skills` | `pnpm task` CLI, task templates, agent skills `task-plan` / `task-run` / `task-coordinate` (ENG-538, ENG-539) | `packages/repo-skills/README.md` |

How to work, step by step: `docs/workflow.md`. Where to find what: `docs/codebase-summary.md`.
Starting a new project from this repo: `docs/new-project.md`; an agent asks its §0 intake questions
(product and the apps to build, foundation, how the work is split) before it clones or plans anything.

## Rules that apply everywhere

1. **Spec first** (ENG-531): behaviour the spec does not describe is written into the spec in the
   same commit; `pnpm lint:spec` reports 0 duplicates.
2. **Generators first** (ENG-510): a Rust module, operation, job, event, component or
   migration (`rust:*`), and a web page, feature, composable, mobile feature, screen, hook or core enum starts
   from `pnpm gen <target>` (`pnpm gen --help`).
3. **Names**: web and mobile files and folders kebab-case; Rust crates and files snake_case
   (`pnpm lint:names`); API infrastructure in `crates/kernel` and `crates/infra`, domain code in
   `crates/modules/<name>` (ENG-580, ENG-595).
4. **REST contract**: `fooBar` operations with one tag (the module; `admin-<module>` for staff
   operations, which start with `admin` and live under `/v1/admin`), payloads with named fields,
   pages `{ data, pageInfo }` on `first` / `after`, errors `application/problem+json` with `code`
   (ENG-58..66, ENG-585); `pnpm --filter rust-api check:schema-names` passes. Clients call only the
   Orval-generated service layer of `apps/rust-api/openapi.yaml` (ENG-66, ENG-131, ENG-230).
5. **Enums and limits** a client needs live in `packages/core` (ENG-104, ENG-240, ENG-320).
6. **UI text** is never hard-coded: EN and VI keys, default locale EN (ENG-84..88, ENG-111..113).
7. **Schema changes are sqlx migrations** (ENG-400): `pnpm gen rust:migration <module> <what>`
   (or `pnpm --filter rust-api db:new <module>_<what>`), then `pnpm --filter rust-api db:migrate`;
   commit the file, never edit an applied one.
8. **No cross-module foreign keys**; a table with a member id is listed in
   `apps/rust-api/crates/modules/users/src/domain/registry.rs` (ENG-129,
   `pnpm --filter rust-api check:user-data`). Another module is used only through
   `modules/<other>_port`, and a consumer declares the trait it needs in its own `app/` (ENG-581,
   ENG-583).
9. **Toolchain**: Node 24.22 (`.nvmrc`), pnpm 10, Rust stable (`apps/rust-api/rust-toolchain.toml`, rustup) (ENG-530, ENG-580). After a
   pull: `pnpm install && pnpm generate` (core and email `dist`, the exported mail templates,
   `apps/rust-api/openapi.yaml`, both Orval outputs; generated code is gitignored and never committed,
   ENG-545, `pnpm check:generated`).
10. **Dependencies** (ENG-534, ENG-535): exact versions only; never `pnpm dedupe`, `pnpm up -r` or
    a bare `pnpm update`; `react` / `react-dom` / their types are pinned once in
    `pnpm-workspace.yaml` `overrides`.
11. **Gates before a commit** (ENG-532): `pnpm format` and `pnpm format:check` (markdown is
    formatted by hand); the gates of each app touched (rust-api `pnpm gates:rust`, ENG-594; web `pnpm --filter web
    check-types` and `pnpm check:api:web`; mobile `pnpm --filter mobile typecheck` and
    `pnpm check:api:mobile`); `pnpm typecheck:all` before syncing. No `build`; tests only in test
    tickets (ENG-441).
12. **Commits** (ENG-533): `<area>: <what>`, the task id (`RB-12.1`) on its own line; never a
    `Co-Authored-By` or AI attribution line.
13. **Docs** (ENG-536): rules live in the spec; docs cite rule IDs and name only commands that
    exist; `pnpm check:docs` passes.

## Working as a worker

Several agents on several machines share one `origin` (GitHub); each worker has its own branch.
Two modes (ENG-560); a brief from `pnpm task prompt` says which.

- **Solo** (`master` is the integration branch): before a ticket,
  `git fetch origin && git rebase origin/master`, the setup of rule 9, then
  `pnpm task start RB-12.1`. When the ticket's gates pass: `pnpm task done RB-12.1`, commit,
  `scripts/worker-sync.sh` (rebases on `origin/master`, stops on a duplicate task number, pushes to
  `master`, retries).
- **Coordinated plan** (`task-coordinate`, the plan branch `plan/rb-12` is the integration branch):
  work in the phase's worktree on `task/rb-12-1`, commit there and stop. Never push, never run
  `scripts/worker-sync.sh`, never rebase; to take newer plan work, `git merge plan/rb-12`. The
  coordinator merges, and the plan reaches `master` in one pull request.

Conflicts, lockfile and ownership rules: ENG-537 and `docs/workflow.md` *Sync with other workers*.
A native dependency added to `apps/mobile` is reported: the dev client must be rebuilt (ENG-535).
