---
title: "RB-3.1 Kernel http: member and admin guards with late-bound validators"
id: RB-3.1
kind: phase
plan: RB-3
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-1
blocked_by: []
specs: [ENG-584, ENG-585]
created: 2026-11-07
updated: "2026-11-07"
order: 1
started: "2026-11-07"
finished: "2026-11-07"
minutes: 3
---

# RB-3.1 Kernel http: member and admin guards with late-bound validators

Plan: [RB-3](./plan)

## Goal

`rb_kernel_http` has `MemberAuth` and `AdminAuth` axum extractors over a `Guards` value in `Deps` whose member and admin validators are bound after the modules are built, with the Go refusal behaviour and the Go OpenAPI security schemes; no module uses them yet.

## Spec

ENG-584 (Deps), ENG-585 (problem codes), ENG-592 (security scheme names equal Go); Go `apps/api/middleware/auth.go`, `apps/api/common/httpx/httpx.go`.

## Files owned

- Create: `apps/rust-api/crates/kernel/http/src/guard.rs`
- Modify: `apps/rust-api/crates/kernel/http/src/{lib.rs,openapi.rs}` (export, security schemes)
- Modify: `apps/rust-api/crates/kernel/platform/src/lib.rs` (one `guards: Arc<Guards>` field)
- Modify: `apps/rust-api/crates/app/src/lib.rs` or the Deps builder (construct one Guards)
- Modify: `docs/rust-api-architecture.md` (one paragraph *Guards* under *Ports and wiring*)

## Go to mirror

- `apps/api/middleware/auth.go` (MemberValidator, AdminValidator, Guards, bearer, authMember, authAdmin)
- `apps/api/common/httpx/httpx.go` (principal in context)
- security names `MemberSecurity` / `AdminSecurity` in `apps/api/openapi.yaml` `components.securitySchemes`

## Operations, tables, jobs, events

- No operation; the security schemes `components.securitySchemes` equal Go (names, type `http`, scheme `bearer`, bearerFormat).

## Steps

1. Read `apps/api/middleware/auth.go`: the token source (Authorization bearer only, and the realtime subprotocol case stays in `rb_infra_realtime`), the codes on a missing / malformed / refused token, what the principal carries (member id, session id; admin id, role).
2. In `guard.rs`: traits `MemberValidator` and `AdminValidator` (object safe, async, return the principal or `AppError`), `Guards { member: OnceLock<Arc<dyn MemberValidator>>, admin: OnceLock<…> }` with `bind_member` / `bind_admin` (a second bind is a boot error), extractors `MemberAuth(MemberPrincipal)` and `AdminAuth(AdminPrincipal)` implementing `FromRequestParts` that read `Guards` from the router state / `Deps`.
3. Add the two security schemes to the OpenAPI assembly with the Go names, and a helper so an operation declares `security(("MemberSecurity" = []))` exactly as Go lists it.
4. Add `guards` to `Deps`; build one in `rb_app`; nothing binds yet (RB-3.3 binds member, RB-4.1 admin).
5. Document the pattern in `docs/rust-api-architecture.md` (cite ENG-584) and leave stubs: unit `guard.rs` missing header, wrong scheme, unbound validator, refused token passes the validator code through.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-3` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] `MemberAuth` / `AdminAuth` compile in a sample handler (doc example or the stub test); `pnpm --filter rust-api openapi` shows the two schemes equal to Go.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-3` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- Security schemes `memberBearer` / `adminBearer` were already in `openapi::base` (RB-1); added
  `member_security()` / `admin_security()` (Go `MemberSecurity` / `AdminSecurity`). Rust output equals Go.
- An unbound validator is 500 `INTERNAL`, as Go `authMember` (`apperror.Internal(errNoValidator)`),
  not 401 as the plan Design says; Go is the contract.
- The extractors read `Guards` through `GuardState` on the router state (orphan rules forbid
  `FromRef<Arc<UseCases>>` for `Arc<Guards>` in a module crate): a module's state implements it.
- Validators return a boxed future (`ValidateFuture`), so no new dependency.
- Outside *Files owned*: the Deps builder is `crates/app/src/drivers.rs` (one `guards` line).
- Tests needed (unit, `crates/kernel/http/src/guard.rs`): bearer parsing like Go; missing header
  401; wrong scheme 401; unbound validator 500 (member and admin); refusal passes the validator
  code through; a second bind returns `AlreadyBound`.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 3m: MemberAuth/AdminAuth extractors over late-bound Guards in Deps, Go bearer/refusal behaviour, member_security/admin_security helpers; schemes equal Go
