# Rust API architecture

Where code goes in `apps/rust-api` and why. The rules are `ENG-580..599` in
`apps/specs/specs/oxbourse/engineering.md` (section *Rust API*); this page is the map and the
procedure, never a second copy of a rule. Business behaviour is in the module specs: the API does
what they say (plan RB-1 *Design* for the layout).

## Layout (ENG-580, ENG-595)

One Cargo workspace. Crate folders are snake_case, crate names `oxb_<group>_<name>`.

```
apps/rust-api/
  Cargo.toml            members, [workspace.lints], [workspace.dependencies] (exact pins, ENG-597)
  rust-toolchain.toml   stable + rustfmt + clippy
  package.json          the pnpm scripts (dev, format, lint, typecheck, openapi, check:*)
  tools/                Node checks: check_structure, check_enums, check_schema_names,
                        check_migrations, check_user_data, check_lint_profile
  crates/
    bins/<process>             oxb_bin_*      processes (ENG-580, ENG-584)
    kernel/{core,config,db,http,money,platform,testkit}   oxb_kernel_*   shared vocabulary
    engines/<e>                oxb_engine_*   pure engines, no IO (ENG-581)
    infra/<component>          oxb_infra_*    one crate per component, drivers behind features
    modules/<m>                oxb_mod_<m>    one crate per domain module
    modules/<m>_port           oxb_mod_<m>_port   only when another module uses <m>
    app                        oxb_app        wiring
```

| Crate | Holds |
|---|---|
| `oxb_kernel_core` | `AppError`, `codes`, problem+json, ids (UUID v7), `paging`, `Clock`, validation, `enums` |
| `oxb_kernel_config` | `Config`, read once from env (ENG-591) |
| `oxb_kernel_db` | `Db` pool, `Tx`, `Conn`, `in_tx` (ENG-586) |
| `oxb_kernel_http` | axum helpers, extractors, middleware, OpenAPI assembly, `ModuleRouter` |
| `oxb_kernel_money` | `Money`, the fixed-point amount of one asset with checked arithmetic (LED-1..3) |
| `oxb_kernel_platform` | `Deps` and the `Module` trait |
| `oxb_kernel_testkit` | test boot, builders, fakes (a `[dev-dependencies]` entry only) |

## Dependency rules (ENG-581)

`bins/*` → `app` → `modules/<m>` → `modules/<other>_port`, `infra/*`, `kernel/*`; a module also
uses the `engines/*` whose rules it owns. A module never
depends on another module's crate; `kernel/*` and `infra/*` never depend on `modules/*`.
`kernel/platform` is the one kernel crate that also depends on `infra/*` (`Deps` holds their
traits). Cargo refuses a cycle; `pnpm --filter rust-api check:structure` reads `cargo metadata` and
fails on any other edge, crate name or module layout.

## Layers inside a module (ENG-582)

```
modules/<m>/src/
  lib.rs        Module impl: new(deps, ...), router(), jobs(registry, outbox), openapi(), seed()
  domain/       entities, errors, events, jobs, constants; no I/O, imports no layer
  app/          one use case per file; declares the traits it needs (ports.rs and consumer traits)
  infra/        sqlx repositories implementing the app traits, or the module's store functions
  http/         one file per operation (named after operationId, snake_case) + routes / schemas
```

`app` never imports axum, utoipa or sqlx; `infra` and `http` never import each other; wire types
(`ToSchema` DTOs) live only in `http`. A use case may call its own module's `crate::infra` free
functions in place of a repository trait, inside the transaction it opened (`&mut Tx` or `Conn`,
ENG-586); those functions name no sqlx type in their signature (`check:structure`). Such a use case
is tested in the module's database suite under `TEST_DATABASE_URL`, its pure steps in `domain/` by
unit tests; a use case that needs fakes declares a repository trait (ENG-442, ENG-582). The reference is `crates/modules/appconfig`: read its
`lib.rs`, `app/ports.rs` (the repository trait), `infra/store.rs` (the sqlx implementation) and one
`http/<operation>.rs` before writing a module.

## Ports and wiring (ENG-583, ENG-584)

- A consumer declares the trait it needs in its own `app/` file, in its own types. A module others
  use has a `<m>_port` crate: DTOs, event topics and payloads, no traits, no logic (check:structure
  enforces it).
- `oxb_app` adapts provider to consumer in `crates/app/src/adapters/<consumer>_<provider>.rs`
  (`<consumer>_<provider>_<what>.rs` when a pair has several), type mapping and forwarding only;
  `crates/app/src/modules/<consumer>.rs` builds the module and hands it those adapters. A provider
  not ported yet is a no-op adapter with `// TODO(<task id>)` (ENG-583).
- The consumer's `Providers` struct has one non-optional `Arc<dyn Trait>` per trait, so a forgotten
  provider is a compile error.
- `oxb_kernel_platform::Deps` is what a module receives: `config`, `db`, `clock` and one
  `Arc<dyn Trait>` per component (`cache`, `pubsub`, `events`, `jobs`, `ratelimit`, `tokens`,
  `hasher`, `cipher`, `storage`, `mailer`, `mail`, `sms`, `push`, `audit`, `analytics`,
  `realtime`, `images`…). No globals, no `static` state.
- The module list is `crates/app/src/modules/mod.rs`: one registration file per module
  (`modules/<m>.rs`) and one line in `build()`, in dependency order, so parallel work never edits
  the same lines (ENG-537). `pnpm gen rust:module` writes both.
- *Guards* (ENG-584, ENG-585): `Deps::guards` is one `oxb_kernel_http::Guards` holding the member and
  staff validators, bound after the modules are built (auth `bind_member`, admin `bind_admin`; a
  second bind is a boot error). A handler takes `MemberAuth` or
  `AdminAuth`, which reads `Authorization: Bearer`; a missing or non-bearer header is 401
  `UNAUTHENTICATED`, no bound validator 500, a refusal is the validator's own code. The module's
  state implements `GuardState`, and the operation declares `security(("memberBearer" = []))` or
  `security(("adminBearer" = []))`.
- Processes: `oxb_bin_api` serves HTTP and, in `DEPLOY_MODE=single` with `--worker` on, also the
  workers, the events relay and the schedules; `oxb_bin_worker` runs those without HTTP (cluster);
  `oxb_bin_cli` has `openapi` (no database, no network) and `seed`. Only `bins/*` use `anyhow`.

## Transactions (ENG-586)

The transaction is explicit. A use case opens `Tx::begin(&db)` (or `in_tx(&db, |tx| …)`), passes
`&mut Tx` to every repository, `deps.events.publish(&mut tx, …)` and any consumer method that
writes, then `commit`. A repository takes `oxb_kernel_db::Conn` (`tx.conn()`, or the pool's), never
`impl PgExecutor`, so the traits in `app/` stay free of sqlx and object safe. `tx.nested()` is a
savepoint; `tx.after_commit(fut)` runs work that is not a domain event (a realtime announce, a
provider call) once, after the outermost commit. Dropping a `Tx` rolls back.

## Components and libraries (ENG-587, ENG-597)

A component is `infra/<x>`: one object-safe async trait every caller uses and one module per driver
behind a cargo feature (`memory`, `redis`, `postgres`, `smtp`, `log`, `s3`…). `oxb_app/drivers.rs`
picks the driver from an env value (`CACHE_DRIVER`, `QUEUE_DRIVER`, `<X>_PROVIDER`).
Every driver passes one shared `contract` suite. A library is widely used in production, never a
pre-release, pinned exact once in `[workspace.dependencies]`, and its types never cross a module's
public API. A new component starts from `pnpm gen rust:component <name> <driver>`.

## Errors (ENG-585)

Every client-visible refusal is `oxb_kernel_core::AppError` built by a constructor in the module's
`domain/errors.rs` over the shared `codes` (the same strings as `@repo/core` `ErrorCode`, checked by
`check:enums`). The body is the `Problem` shape (`title` is the HTTP status text, `code` is what
clients branch on, field details under `errors`, code-specific members under `extra`). A request the
schema refuses is 422 `VALIDATION_FAILED`; anything unexpected is 500 `INTERNAL` with the request
id.

## Jobs and events (ENG-588, ENG-589)

Jobs run on apalis behind `oxb_infra_queue` (`Queue`, `JobRegistry`); names are
`<module>.<job-kebab>`, declared in `domain/jobs.rs` with one payload struct each; only `app` use
cases enqueue, and `Module::jobs` registers one thin handler per name (a declared name without a
handler fails boot). Schedules are `registry.schedule(id, cron, job)`. A domain event is
`<module>.<pastTenseCamel>`, published into the `outbox_events` table in the caller's
transaction; the relay (worker role) fans it out to listener jobs, registered with
`oxb_infra_events::listen` in the listener's own `jobs()`. Never run background work in a task a
request spawns. Start from `pnpm gen rust:job` and `pnpm gen rust:event`.

## Realtime (ENG-590)

`oxb_infra_realtime` is the WebSocket hub with the wire behaviour of ENG-590. Modules announce through
`deps.realtime` (and end sockets with `deps.realtime_closer`), after commit; only the realtime
module uses `deps.hub` for the upgrade route, which is outside the OpenAPI contract.

## Contract and schema (ENG-592, ENG-593)

The Rust API writes the contract: `apps/rust-api/openapi.yaml` comes from
`pnpm --filter rust-api openapi` (part of `pnpm generate`, gitignored) and both Orval outputs read
it. Schemas are named with `#[schema(as = …)]`, unique across modules. The schema is the sqlx
migrations in `apps/rust-api/migrations` (one baseline, then one file per change), applied by
`pnpm --filter rust-api db:migrate` (`oxb_bin_cli migrate up`) and seeded by
`pnpm --filter rust-api seed` (ENG-400, ENG-550).

## Checks and gates (ENG-594)

| Command | What |
|---|---|
| `pnpm check:rust` | `cargo fmt --check`, clippy `-D warnings`, `cargo check`, `check:structure` |
| `pnpm gates:rust` | `check:rust`, `lint:names`, `format:check` |
| `pnpm --filter rust-api check:migrations` | migration names, one baseline, no edit of a published file (ENG-550) |
| `pnpm --filter rust-api check:user-data` | every table with a member id is in the users registry (ENG-129) |
| `pnpm --filter rust-api check:enums` | enums and codes equal `packages/core` (ENG-596) |
| `pnpm --filter rust-api check:schema-names` | no two `ToSchema` types under one name |
| `pnpm gen:check` | the generators still produce code that passes the gates |

No gate needs a database, Docker or the network; tests run only in test tickets (ENG-441).
Set `CARGO_TARGET_DIR` to a shared folder when several worktrees build on one machine.

## Generators (ENG-510)

`pnpm gen --help` lists them; add `--dry` to print the plan without writing.

| Command | Writes |
|---|---|
| `pnpm gen rust:module <name>` | the crate `modules/<name>` with the layers, its `oxb_app` registration file and list line |
| `pnpm gen rust:operation <module> <fooBar> <method> </path>` | `app/<foo_bar>.rs` (use case) and `http/<foo_bar>.rs` (DTOs, `#[utoipa::path]`, handler) |
| `pnpm gen rust:job <module> <job-name> [--cron "<spec>"]` | job name and payload, `app/<job_name>_job.rs`, the handler at the `// gen:jobs` marker |
| `pnpm gen rust:event <module> <pastTenseCamel> [--listen <module>]` | topic and payload in the `_port` crate, `publish_<name>`, optional listener |
| `pnpm gen rust:component <name> <driver>` | `infra/<name>`: trait, error, driver behind a feature, `contract` suite |

Generate, then fill in the `TODO`s; do not copy a neighbour.

## Worked example: `appconfig`

`crates/modules/appconfig` (`oxb_mod_appconfig`) serves the public reads `appStatus`,
`legalDocumentVersions` and `legalDocument`.
`app/ports.rs` holds the repository trait, `infra/store.rs` implements it with runtime
`sqlx::query_as`, `app/legal_provider.rs` is what other modules consume through
`oxb_mod_appconfig_port`, `http/` has one file per operation, and `crates/app/src/modules/appconfig.rs`
is its registration. It has no consumer traits, jobs or events; read the generated sample of
`pnpm gen rust:module` for those.

## Add a module

1. **Spec first** (ENG-531): the module's spec and its business rules are written (or changed) in
   `apps/specs/specs/oxbourse/` in the same commit; `pnpm lint:spec`.
2. **Contract**: decide the operations (operationId, tag, path, schemas, problem codes) by
   ENG-58..66 and ENG-592.
3. `pnpm gen rust:module <name>`, then `pnpm gen rust:operation …` for each operation, `rust:job`
   and `rust:event` for each job and event.
4. **Domain**: entities, errors (constructors over the shared codes), constants, event and job
   declarations in `domain/`; limits and enums a client needs come from `packages/core`
   (ENG-596; add the Rust mirror and run `check:enums`).
5. **Use cases** in `app/`, one per file; declare the traits they need, the repository and the
   consumer traits for other modules (ENG-583); transactions as in ENG-586.
6. **Schema**: a table is a new migration (`pnpm gen rust:migration <module> <what>`, ENG-400,
   ENG-593); a table with a member id is listed in the users registry (ENG-129). **Repositories**
   in `infra/`: runtime queries, `FromRow`, `oxb_kernel_db::Conn`.
7. **Ports**: if another module consumes this one, fill `<name>_port` (DTOs, topics, payloads); for a
   provider this module consumes, write the adapter in `crates/app/src/adapters/` or a no-op with
   `// TODO(<task id>)`.
8. **Wire**: the generator added the registration file and list line; keep dependency order.
9. **Checks**: `pnpm generate`, `pnpm --filter rust-api check:enums`, `check:schema-names`,
   `check:migrations`, `check:user-data`, `pnpm gates:rust`.
10. **Tests** belong to the plan's test phase (ENG-441): leave `#[ignore = "test ticket: <scenario>"]`
    stubs next to the code and list them in the ticket's Notes.
