---
title: "RB-1.6 kernel/db: pool, Tx carrier, savepoints, after_commit"
id: RB-1.6
kind: phase
plan: RB-1
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-6
blocked_by: [RB-1.3]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 6
started: "2026-11-07"
finished: "2026-11-07"
minutes: 1
---

# RB-1.6 kernel/db: pool, Tx carrier, savepoints, after_commit

Plan: [RB-1](./plan)

## Goal

`rb_kernel_db` wraps sqlx: pool from config (lazy connect so `/healthz` and `cli openapi` need no DB), a `Tx` type that is the only transaction carrier (begin, savepoint when nested, commit, rollback on drop), `after_commit` callbacks run once after commit on a detached task, helpers for one optional row and for constraint-name to `AppError` mapping (unique, foreign key, check).

## Spec

Go `common/dbtx` and *Transactions* in `docs/api-architecture.md`; ENG-489; RB-1.2 transaction rule.

## Files owned

- Create/modify: `apps/rust-api/crates/kernel/db/**`.

## Steps

1. Design the API so a repository takes `&mut Tx` or the pool through one trait (`Executor`-like) and cannot open a second connection while a transaction is open (the Go pool-freeze lesson).
2. `in_tx(|tx| async move { ... })` helper with the borrow shape that compiles cleanly (boxed future or the `async closure` form of the current stable Rust); document it in rustdoc with an example.
3. Runtime queries only.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-6` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] rustdoc example of a use case doing two writes and an after-commit action in one transaction.

## Gates

- [ ] `pnpm gates:rust`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.6 blocked`, never done.

## Notes

- Shipped `rb_kernel_db` (ENG-586): `Db` (lazy `PgPool` from `DbOptions`, `statement_timeout` on every
  connection, `begin`, `conn`, `pool` for infra only, `close`), `Tx<'c>` (wraps
  `sqlx::Transaction`; `nested()` savepoint borrowing its parent, `commit` / `rollback` / rollback on
  drop, `after_commit(fut)` spawned once after the outermost commit, a savepoint hands its queue to
  the parent on commit and drops it on rollback, `advisory_lock`), `Conn` (pool or the tx connection,
  never both; `acquire()` gives a `ConnGuard` deref to `PgConnection`), `first` (one optional row),
  `DbError` (`Constraint { kind, constraint }` for unique / foreign key / check, else `Other`) and
  `map_constraint(err, &[("name", ctor)])` into any `E: From<DbError>`.
- `in_tx(&db, |tx| Box::pin(async move { ... }))`: boxed `Send` future, because a stable async closure
  cannot promise `Send` for axum. Rustdoc examples (use case with two writes + after-commit, `first`,
  `map_constraint`, `in_tx`) are `no_run` and compile.
- Why `Conn` and not `impl PgExecutor` (ENG-586 wording): `app` traits must not name sqlx and must stay
  object safe (`Arc<dyn Repo>`); implementing `sqlx::Executor` on our enum depends on sqlx-core's
  `offline` feature (`describe`), so `Conn::acquire` is the one code path. Suggest ENG-586 say
  "`rb_kernel_db::Conn` (the pool or the transaction)" in place of `impl sqlx::PgExecutor`.
- For RB-1.4: `AppError` should `impl From<rb_kernel_db::DbError>` (500 `INTERNAL`, cause kept) so
  `map_constraint` and `?` work; kernel/db does not depend on kernel/core.
- For the config / app phases: `DbOptions` maps `DATABASE_URL`, `DB_MAX_OPEN_CONNS` →
  `max_connections`, `DB_MAX_IDLE_CONNS` → `min_connections`, `DB_CONN_MAX_LIFETIME_S` →
  `max_lifetime`, `DB_STATEMENT_TIMEOUT_MS` → `statement_timeout`; `DbOptions::new` has the Go defaults.
- No new library: sqlx, thiserror, tokio, tracing from `[workspace.dependencies]`. Outside Files owned:
  `apps/rust-api/Cargo.lock` (resolved entries for these deps).
- Tests needed (stubs in `crates/kernel/db/src/lib.rs` `mod tests`, all integration on Postgres in
  `crates/kernel/db/tests/tx.rs`): commit of two writes spawns after_commit once; drop without commit
  rolls back and discards after_commit; `in_tx` rolls back on `Err`; nested commit defers after_commit
  to the outer commit; nested drop rolls back to the savepoint only; unique / FK / check map by
  constraint name; lazy pool builds with no database; `statement_timeout` set on each connection.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 1m: rb_kernel_db: lazy Db pool, Tx carrier (savepoints, rollback on drop, after_commit), Conn, first, DbError + map_constraint, in_tx; rustdoc examples compile
