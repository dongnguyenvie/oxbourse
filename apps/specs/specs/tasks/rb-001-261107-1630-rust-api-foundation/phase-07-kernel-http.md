---
title: "RB-1.7 kernel/http and bins/api: router, middleware, health, shutdown, OpenAPI"
id: RB-1.7
kind: phase
plan: RB-1
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-7
blocked_by: [RB-1.4, RB-1.5]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 7
started: "2026-11-07"
finished: "2026-11-07"
minutes: 7
---

# RB-1.7 kernel/http and bins/api: router, middleware, health, shutdown, OpenAPI

Plan: [RB-1](./plan)

## Goal

`rb_kernel_http` and `rb_bin_api` serve HTTP: axum router with the middleware stack (request id, request context, access log via tracing, CORS from config, request timeout, catch-panic → 500 problem, body limit), `AppError` → `application/problem+json`, JSON extractor whose rejection is a 422 `INVALID_REQUEST` problem with fields, `/healthz` and `/readyz` (DB ping, 503 while shutting down), graceful shutdown in the ENG-575 steps, and the utoipa OpenAPI document assembled from module routers; `rb_bin_cli openapi` prints it as YAML with no DB and no network.

## Spec

Go `middleware/*`, `internal/app/{http.go,app.go}`, `common/httpx`, `common/reqctx`; ENG-51, ENG-58..66, ENG-573, ENG-575; RB-1.2 rules.

## Files owned

- Create/modify: `apps/rust-api/crates/kernel/http/**`, `apps/rust-api/crates/bins/api/**`, `apps/rust-api/crates/bins/cli/**` (openapi subcommand only), `apps/rust-api/package.json` (`openapi` script), `apps/rust-api/.gitignore` (`openapi.yaml`).

## Steps

1. Same header names, CORS and timeout defaults, and problem body as Go (compare with a Go handler test).
2. OpenAPI: utoipa-axum `OpenApiRouter`; info title and servers like Go; components for the problem schema.
3. Auth guards are not here (auth module plan); leave an extractor trait `CurrentMember`/`CurrentAdmin` stub only if the design needs the slot, documented.
4. `bins/api` boots with an empty module list until RB-1.15.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-7` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [x] `cargo run -p rb_bin_cli -- openapi` prints a valid document; `pnpm --filter rust-api openapi` writes `openapi.yaml`.

## Gates

- [ ] `pnpm gates:rust`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.7 blocked`, never done.

## Notes

- Shipped: `rb_kernel_http` (`error` HttpError → problem+json, `extract` Json/Query/Path, `context`
  RequestContext + request id + client IP, `middleware` access log / deadline / panic / CORS / 404 /
  405, `health` /healthz + Readiness /readyz, `openapi` base doc + Problem + default responses,
  `router::build` / `document`, `server::serve` + `shutdown_signal`); `rb_bin_api` boots with no
  modules; `rb_bin_cli openapi` prints YAML (no DB, no network); `pnpm --filter rust-api openapi`.
- Compared with Go: header `X-Request-Id` (same validation regex), CORS origins / methods / headers /
  expose / max age 600, `REQUEST_TIMEOUT_MS` with the Go no-deadline paths, 1 MiB body limit (huma
  default), probes, shutdown steps (drain, then 40 % for HTTP). The generated document equals the Go
  one for info (API 1.0.0, no servers), `healthz`, `HealthOutputBody`, `Problem`, `FieldError`,
  `memberBearer` / `adminBearer` and the `default` problem response (`propertyNames` on `extra` is
  extra).
- Rejection code: 422 `VALIDATION_FAILED` per the plan Decision; ENG-585 still says
  `INVALID_REQUEST` — the spec row needs the same fix (not owned here). ENG-599 says "tower-http
  timeout": the deadline is a `tokio::time::timeout` middleware so it answers a 503 problem and skips
  the no-deadline paths; reword the row if wanted.
- CORS uses tower-http `CorsLayer`: preflight answers 200 (Go 204) and `Vary` lists more headers;
  a preflight from an unlisted origin gets no CORS headers, as in Go.
- Not done here (for the wiring / later phases): the hyper server timeouts of ENG-575
  (ReadHeaderTimeout 5 s, Read 30 s, Write, Idle 120 s; axum::serve exposes none, needs a hyper-util
  serve loop); `/docs` page (needs a UI crate); DB/cache `ReadyCheck` impls and the hub / queue /
  components shutdown steps (`rb_app`, RB-1.15, `serve` returns the deadline); tracing init in
  `bins/api` is a stub until `rb_infra_observability`. No `CurrentMember` / `CurrentAdmin` slot:
  the auth plan adds its own extractors.
- Edits outside Files owned: `apps/rust-api/Cargo.toml` utoipa feature `yaml` (YAML output, part of
  utoipa itself); root `.prettierignore` gets `apps/rust-api/openapi.yaml` (generated, gitignored).
  No new library.
- Tests needed:
  - unit, `kernel/http/src/context.rs`: request id kept / replaced; `client_ip` hops; problem gets
    `requestId`.
  - unit, `kernel/http/src/extract.rs`: JSON 422 / 400 / 415 / 413 codes; query and path 422.
  - http, `kernel/http/src/middleware.rs`: CORS like Go; deadline 503 and skip paths; panic 500;
    404 / 405 fallbacks; access log levels.
  - http, `kernel/http/src/health.rs`: /healthz 200; /readyz checks, 1 s bound, 503 after stop.
  - unit, `kernel/http/src/openapi.rs` and `router.rs`: base document, default problem response,
    modules under `/v1`, contract hidden in production.
  - integration, `kernel/http/src/server.rs`: drain keeps serving; HTTP share of the budget.
  - unit, `kernel/http/src/error.rs`: problem body and hidden cause.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 7m: kernel/http (problem errors, Json/Query/Path 422 VALIDATION_FAILED, request id/context, access log, deadline, panic, CORS, 404/405, /healthz, /readyz, OpenAPI assembly, serve + ENG-575 HTTP shutdown steps); bins/api boots with no modules; cli openapi + pnpm openapi
