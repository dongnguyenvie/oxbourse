---
title: "RB-1 Rust API foundation: workspace, kernel, infra, wiring, first module"
id: RB-1
kind: plan
priority: P0
owner:
specs: []
mode: coordinated
planBranch: plan/rb-1
created: 2026-11-07
order: 1
---

# RB-1 Rust API foundation: workspace, kernel, infra, wiring, first module

## Overview

This repo is forked from go-ts-boilerplate to become a **Rust + TypeScript boilerplate**. Its API
is ported from Go (`apps/api`) to Rust (`apps/rust-api`), one module at a time, while the Go API
keeps running so web and mobile never break. RB-1 builds the foundation every module needs: a
Cargo workspace, the shared kernel, the infrastructure components behind traits, the wiring, the
checks and generators, and `appconfig` as the reference module. Later plans port the other modules
and finally remove the Go API.

## Spec

- New engineering rules for the Rust API, written by RB-1.2 in
  `apps/specs/specs/boilerplate/engineering.md` (`ENG-<n>`, next free numbers). Every other phase
  cites them.
- Existing rules that keep holding for the Rust API: the REST contract (ENG-51, ENG-58..66), errors
  and codes mirrored in `@repo/core` (ENG-52, ENG-574), modules and ports (ENG-350, ENG-470..476),
  jobs and events (ENG-91, ENG-102, ENG-103, ENG-483..486), deploy modes (ENG-488, ENG-569), HTTP
  runtime and shutdown (ENG-575), tests last (ENG-441).
- Reference design: `docs/api-architecture.md` (the Go API). It is the source of *what* the backend
  does, not of *how* the Rust code is laid out.

## Design

**Principles (owner, 2026-11-07).** Follow the best Rust structure, not the Go one: modules,
scalable. Use widely adopted libraries and wrap them behind our own traits; write our own code
only where no such library exists. Stable means widely used in production; no pre-release
(alpha / beta / rc) and no little-used crate.

**Layout** (`apps/rust-api`, a Cargo workspace; crate folders snake_case):

```
apps/rust-api/
  Cargo.toml              workspace: members, [workspace.lints], [workspace.dependencies] (exact pins)
  rust-toolchain.toml     stable channel, rustfmt + clippy
  package.json            pnpm scripts (dev, format, format:check, lint, typecheck, openapi, test)
  crates/
    bins/api/             HTTP; in DEPLOY_MODE=single also the workers, relay and schedules
    bins/worker/          workers, events relay, schedules; no HTTP (cluster)
    bins/cli/             subcommands: openapi (no DB, no network), seed
    kernel/core/          AppError + error codes + problem+json, ids (UUID v7), paging, clock, validate, enums
    kernel/config/        typed config from env (same names as apps/api/.env.example), passed explicitly
    kernel/db/            sqlx PgPool, Tx (transaction, savepoints, after_commit)
    kernel/http/          axum helpers: problem responses, extractors, middleware, OpenAPI assembly
    kernel/platform/      Deps: the components a module receives (Arc<dyn Trait> fields)
    kernel/testkit/       app boot for tests, builders, fakes
    infra/<component>/    trait + drivers behind cargo features (cache, pubsub, ratelimit, queue,
                          events, mailer, sms, push, storage, imageproc, security, audit,
                          observability, realtime)
    modules/<m>/          one crate per domain module:
      src/lib.rs          Module: new(deps, providers), router(), jobs(registry)
      src/domain/         entities, errors, events, jobs, constants
      src/app/            one use case per file; declares the traits it needs (ports it consumes)
      src/infra/          sqlx repositories (runtime queries, FromRow)
      src/http/           one file per operation: handler, request/response DTOs (utoipa)
    modules/<m>_port/     only when other modules use <m>: DTOs, event topics and payloads
    app/                  wiring: Deps from config, driver choice, module list, adapters between
                          ports, router merge, job registry, shutdown
```

**Dependency rules** (Cargo enforces most; RB-1.21 checks the rest with `cargo metadata`):
`bins` → `app` → `modules/*` → `modules/*_port`, `infra/*`, `kernel/*`. A module never depends on
another module's crate, only on its `_port`; `kernel/*` and `infra/*` never depend on `modules/*`.
A consumer declares the trait it needs; `app` adapts the provider to it. `Providers` structs have
non-optional fields, so a missing provider is a compile error.

**Libraries** (wrapped; modules see only our traits). Each phase pins the latest release that is
widely used in production at the time, exact (`=x.y.z`) in `[workspace.dependencies]`:

| Concern | Library |
|---|---|
| Runtime, HTTP | tokio, axum, tower, tower-http |
| OpenAPI | utoipa, utoipa-axum |
| DB | sqlx (Postgres, runtime queries; no compile-time `query!` so gates need no DB) |
| Errors | thiserror (libs), anyhow (bins only) |
| Config | figment (env provider) + dotenvy |
| Validation | validator |
| Serde, ids, time | serde, serde_json, uuid (v7), time or chrono (RB-1.2 picks one) |
| Queue | apalis 0.7 line (apalis-sql postgres, apalis-redis, apalis-cron); not the 1.0 rc |
| Cache, pubsub | moka and tokio broadcast (memory), redis + deadpool-redis (redis) |
| Rate limit | governor (memory); fixed window on the cache (redis) |
| Mailer | lettre (SMTP) + a log driver |
| SMS, FCM, store verify | reqwest |
| APNs | a2 |
| Storage | opendal (S3) or aws-sdk-s3 presign (RB-1.12 picks by presign support) |
| Images | image |
| Security | jsonwebtoken, argon2, aes-gcm, rand |
| Observability | tracing, tracing-subscriber, sentry (+ sentry-tower) |
| Tests | tokio test, tower ServiceExt::oneshot, testcontainers |

Own code only where no adopted library exists: the outbox relay (RB-1.10), the realtime hub over
pubsub (RB-1.14), and the thin wrappers and wiring.

**Contract.** During the port the Go API stays the contract source: Orval reads
`apps/api/openapi.yaml`. Every Rust operation matches the Go one (method, path, `operationId`, tag,
request and response schemas, problem codes); `pnpm check:rust-contract` (RB-1.17) proves it. The
switch of Orval to `apps/rust-api/openapi.yaml` happens in the plan that removes the Go API.

**Schema.** During the port the goose migrations of `apps/api/migrations` own the schema; the Rust
API reads and writes the same tables and owns no migration. The plan that removes the Go API moves
the schema to sqlx migrations (one new baseline; no deployed database yet).

**Gates.** `pnpm check:rust` = `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo check --workspace --all-targets`; part of `typecheck:all`; `pnpm gates:rust` adds
`lint:names` and `format:check`.

## Sizing

| Unit | Size | Phase |
|---|---|---|
| Fork names, product line, task system | S | RB-1.1 |
| Rust engineering rules | M | RB-1.2 |
| Workspace skeleton, gates | M | RB-1.3 |
| kernel core / config / db / http | 4 × M | RB-1.4..1.7 |
| infra: cache+pubsub+ratelimit, queue, events, messaging, storage, security, realtime | 7 × M | RB-1.8..1.14 |
| Wiring, bins, deploy modes | M | RB-1.15 |
| Reference module `appconfig` (public reads) | M | RB-1.16 |
| Structure check (guard rail, right after the skeleton) | S | RB-1.21 |
| Contract, enum and constants checks | M | RB-1.17 |
| Generators | M | RB-1.18 |
| Docs | M | RB-1.19 |
| Tests | L (may split into fix phases) | RB-1.20 |

Waves (3–4 workers): RB-1.1 → RB-1.2, RB-1.3 → RB-1.4, RB-1.5, RB-1.6, RB-1.21 → RB-1.7, RB-1.8, RB-1.9,
RB-1.11 → RB-1.10, RB-1.12, RB-1.13, RB-1.14 → RB-1.15 → RB-1.16 → RB-1.17, RB-1.18 → RB-1.19 →
RB-1.20.

## Decisions

- 2026-11-07 (owner): Rust backend in its own repo (this fork), not inside go-ts-boilerplate.
- 2026-11-07 (owner): best Rust structure with modules, not a copy of the Go layout; popular
  libraries wrapped behind our traits; stable = widely used in production, no pre-release.
- 2026-11-07: Rust lives in `apps/rust-api` (its final name); the Go `apps/api` stays until the
  port is complete, then it is deleted. Task prefix `RB`.
- 2026-11-07: queue on apalis 0.7 (production line), not 1.0 rc; Postgres and Redis drivers plus
  memory for tests, behind our `Queue` trait.
- 2026-11-07: modules talk through `<m>_port` crates and consumer-declared traits; no module
  depends on another module's crate.
- 2026-11-07: Go stays the contract and schema source during the port (see *Design*).
- 2026-11-07: implementation phases need no database: runtime sqlx queries, no `query!` macros,
  no Docker. Tests and DB-backed checks run only in RB-1.20.
- 2026-11-07 apps/rust-api/package.json and root package.json scripts: each phase adds only its own script lines (RB-1.3 owns the file, RB-1.7 adds openapi, RB-1.21 check:structure, RB-1.17 its checks); the coordinator resolves line conflicts at merge.
- 2026-11-07 Time crate is chrono (ENG rule from RB-1.2): RB-1.4 replaces the time pin with chrono in [workspace.dependencies] and switches utoipa/sqlx features to chrono. Workspace members are crates/{bins,kernel,infra,modules}/* plus crates/app; a crate outside those (e.g. a tools crate) adds its own members line.
- 2026-11-07 The 422 code for a request the schema refuses is VALIDATION_FAILED, as the Go API sends it (common/apperror/problem/problem.go); RB-1.7 uses it. Crate prefix for modules is rb_mod_* (workspace). infra crates may depend on other infra crates (realtime on pubsub).
- 2026-11-07 Repositories take rb_kernel_db::Conn (not impl PgExecutor), so app-layer traits stay sqlx-free and object safe.
- 2026-11-07 One sqlx and one redis version in the tree: the workspace uses the sqlx and redis lines apalis 0.7 depends on (sqlx 0.8, redis 0.32), so the queue shares the app's PgPool and no crate is compiled twice.
- 2026-11-07 rb_kernel_platform may depend on infra crates (Deps holds the infra traits); ENG-581 and check:structure allow it.
- 2026-11-07 Push goes through the Expo push service, as the Go API does (component/push/expo, EXPO_ACCESS_TOKEN; the mobile app stores Expo push tokens). FCM / APNs drivers, the a2 crate and PUSH_PROVIDER are removed; the plan's FCM/APNs line was wrong.
- 2026-11-07 Store verification (Go component/storeverify, Deps.Stores) is not in RB-1; the subscriptions port plan adds rb_infra_storeverify. The other Go components were checked against RB-1 and match (2026-11-07 audit after the push mismatch).
- 2026-11-07 _port crates hold DTOs, topics and payloads only, no traits: the consumer declares the trait it needs (check:structure enforces it).

## Phases

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [RB-1.1](./phase-01-fork-setup) | Fork setup: names, product line, task system for the Rust port | infra | sonnet | no | — |
| [RB-1.2](./phase-02-spec-rust-rules) | Spec: Rust API engineering rules | spec | opus | no | RB-1.1 |
| [RB-1.3](./phase-03-workspace) | Workspace skeleton: crates, lints, pinned deps, gates | rust | sonnet | no | RB-1.1 |
| [RB-1.4](./phase-04-kernel-core) | kernel/core: AppError problem+json, codes, ids, paging, clock, validate | rust | sonnet | no | RB-1.3 |
| [RB-1.5](./phase-05-kernel-config) | kernel/config: typed env config of every group | rust | sonnet | no | RB-1.3 |
| [RB-1.6](./phase-06-kernel-db) | kernel/db: pool, Tx carrier, savepoints, after_commit | rust | opus | no | RB-1.3 |
| [RB-1.7](./phase-07-kernel-http) | kernel/http and bins/api: router, middleware, health, shutdown, OpenAPI | rust | opus | no | RB-1.4, RB-1.5 |
| [RB-1.8](./phase-08-infra-cache-pubsub) | infra cache, pubsub, ratelimit: traits, memory and redis drivers | rust | sonnet | no | RB-1.4, RB-1.5 |
| [RB-1.9](./phase-09-infra-queue) | infra queue: apalis wrapper, jobs, schedules, drivers | rust | opus | no | RB-1.6 |
| [RB-1.10](./phase-10-infra-events) | infra events: outbox publish, relay, listeners | rust | opus | no | RB-1.6, RB-1.9, RB-1.24 |
| [RB-1.11](./phase-11-infra-messaging) | infra mailer, sms, push | rust | sonnet | no | RB-1.4, RB-1.5 |
| [RB-1.12](./phase-12-infra-storage) | infra storage and imageproc: opendal S3 presign, image | rust | sonnet | no | RB-1.4, RB-1.5 |
| [RB-1.13](./phase-13-infra-security) | infra security, audit, observability | rust | sonnet | no | RB-1.4, RB-1.5, RB-1.6 |
| [RB-1.14](./phase-14-infra-realtime) | infra realtime: WebSocket hub over pubsub | rust | opus | no | RB-1.7, RB-1.8 |
| [RB-1.15](./phase-15-app-wiring) | app wiring: Deps, drivers, Module trait, deploy modes, bins/worker, cli | rust | opus | no | RB-1.7, RB-1.8, RB-1.9, RB-1.10, RB-1.11, RB-1.12, RB-1.13, RB-1.14 |
| [RB-1.16](./phase-16-module-appconfig) | Module appconfig: the reference module (public reads) | rust | sonnet | no | RB-1.15 |
| [RB-1.17](./phase-17-checks) | Checks: contract, enums and shared constants | rust | sonnet | no | RB-1.16, RB-1.21 |
| [RB-1.18](./phase-18-generators) | Generators: rust module, operation, job, event | rust | sonnet | no | RB-1.16 |
| [RB-1.19](./phase-19-docs) | Docs: Rust API architecture and agent guides | docs | sonnet | no | RB-1.2, RB-1.17, RB-1.18 |
| [RB-1.20](./phase-20-tests) | Tests D: close RB-1, boot single and cluster, success criteria | test | sonnet | no | RB-1.29, RB-1.30, RB-1.31 |
| [RB-1.21](./phase-21-structure-check) | Structure check: crate dependency and layout rules | rust | sonnet | no | RB-1.3 |
| [RB-1.22](./phase-22-fix-storage-presign-with-signed-content) | Fix: storage: presign with signed Content-Length on aws-sdk-s3 | rust | sonnet | no | — |
| [RB-1.23](./phase-23-fix-imageproc-heic-input-and-lossy) | Fix: imageproc: HEIC input and lossy WebP like Go | rust | sonnet | no | — |
| [RB-1.24](./phase-24-fix-deps-one-sqlx-and-one) | Fix: deps: one sqlx and one redis version shared with apalis 0.7 | rust | sonnet | no | — |
| [RB-1.25](./phase-25-fix-queue-goose-migration-for-apalis) | Fix: queue: goose migration for apalis tables, QUEUE_DRIVER=postgres | rust | haiku | no | RB-1.24 |
| [RB-1.26](./phase-26-fix-wiring-leftovers-server-timeouts-docs) | Fix: wiring leftovers: server timeouts, /docs, DbError to AppError, PUSH_PROVIDER | rust | sonnet | no | — |
| [RB-1.27](./phase-27-fix-push-expo-push-service-like) | Fix: push: Expo push service like Go, drop FCM/APNs | rust | sonnet | no | — |
| [RB-1.28](./phase-28-fix-appconfig-versions-array-nullable-like) | Fix: appconfig: versions array nullable like the Go contract | rust | haiku | no | — |
| [RB-1.29](./phase-29-tests-kernel-drivers) | Tests A: kernel (core, config, db) and queue, events, cache, pubsub, ratelimit drivers | test | sonnet | no | RB-1.19, RB-1.26, RB-1.28 |
| [RB-1.30](./phase-30-tests-http-wiring) | Tests B: http, wiring, appconfig, realtime hub | test | sonnet | no | RB-1.19, RB-1.26, RB-1.28, RB-1.32 |
| [RB-1.31](./phase-31-tests-infra-checks) | Tests C: security, storage, imageproc, mailer, sms, push, checks, generators | test | sonnet | no | RB-1.19, RB-1.27, RB-1.28, RB-1.33 |
| [RB-1.32](./phase-32-fix-validation-422-detail-text-differs) | Fix: Validation 422 detail text differs from Go | rust | sonnet | no | — |
| [RB-1.33](./phase-33-fix-smtp-mailer-drops-custom-headers) | Fix: SMTP mailer drops custom headers | rust | haiku | no | — |
| [RB-1.34](./phase-34-tests-cluster-boot) | Tests E: cluster boot with Redis (api --worker=false beside worker) | test | haiku | no | RB-1.20 |
<!-- phases:end -->

## Success criteria

- [x] `pnpm check:rust` and `pnpm typecheck:all` are green; the Go API gates still pass.
- [x] `pnpm --filter rust-api dev` boots in `single` mode on memory drivers and serves `/healthz`,
      `/readyz` and the public `appconfig` reads with the same contract as the Go API
      (`pnpm check:rust-contract`).
- [x] `cmd`-equivalents exist: `bins/worker` runs jobs, relay and schedules (cluster), `bins/cli
      openapi` prints the spec without a database.
- [x] `pnpm gen rust:module <name>` writes a module that compiles and passes the structure check.
- [x] `pnpm lint:spec`, `pnpm check:docs`, `pnpm task check` pass.

## Out of scope

- Porting modules other than `appconfig`'s public reads (next plans: auth + users + admin; files,
  support, notifications, realtime module; the demo modules).
- Switching Orval to the Rust contract, moving migrations to sqlx, deleting the Go API: plan RB-2
  (*Remove the Go API*), blocked until every module is ported.

## Open questions

- None at dispatch.
