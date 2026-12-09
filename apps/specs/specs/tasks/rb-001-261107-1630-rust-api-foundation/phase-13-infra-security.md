---
title: "RB-1.13 infra security, audit, observability"
id: RB-1.13
kind: phase
plan: RB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-13
blocked_by: [RB-1.4, RB-1.5, RB-1.6]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 13
started: "2026-11-07"
finished: "2026-11-07"
minutes: 7
---

# RB-1.13 infra security, audit, observability

Plan: [RB-1](./plan)

## Goal

`rb_infra_security`, `rb_infra_audit`, `rb_infra_observability`: token provider (jsonwebtoken, same claims and lifetimes as Go), password/OTP hasher (argon2, same parameters), field crypto (aes-gcm, compatible with data the Go API encrypted: same key format and nonce layout), audit writer on `&mut Tx`, and observability (tracing-subscriber JSON/pretty by env, sentry + sentry-tower, PostHog client over reqwest).

## Spec

Go `component/{tokenprovider,hasher,crypto,audit,observability}`; RB-1.2 rules.

## Files owned

- Create/modify: `apps/rust-api/crates/infra/security/**`, `apps/rust-api/crates/infra/audit/**`, `apps/rust-api/crates/infra/observability/**`.

## Steps

1. Compatibility first: a token, hash or ciphertext made by Go must verify / decrypt in Rust (both APIs share one database during the port). Write how you checked it in Notes (read the Go code; tests come in RB-1.20).

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-13` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] Each crate compiles; compatibility notes per primitive.

## Gates

- [ ] `pnpm gates:rust`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.13 blocked`, never done.

## Notes

- From RB-1.5: the throwaway JWT key pair and the sample-key production check of config need sha2/rsa (not pinned yet); add them here and wire the check into rb_kernel_config. (from RB-1.5)

- **Compatibility checked** (RB-1 Design, *Schema*; read the Go code, then ran Go against Rust output with throwaway checks, deleted after): _token_ — RS256, `iss=api`, `aud` one-element array, `sid` omitted when empty, `jti` UUID v7, whole-second `iat`/`exp`, zero leeway; a Rust-signed token parsed by `jwt.New(...).Parse` in Go, keys = base64 PEM (PKCS#1/PKCS#8 private, PKIX/PKCS#1 public). _hash_ — PHC `$argon2id$v=19$m=65536,t=3,p=4$salt$key`, unpadded base64, 16-byte salt, 32-byte key; verify reads costs and key length from the stored hash; the PHC reference vector verifies, a Rust hash verified by Go `argon2id.Verify`. _crypto_ — AES-256-GCM, 12-byte iv, 16-byte tag, `b64(iv):b64(tag):b64(body)` padded base64; a Rust value decrypted by Go `Decrypt`. HMAC-SHA256 matched the known vector. _audit_ — same table `admin_audit_events`, IP/UA stored as SHA-256 hex, `before/after_state` jsonb.
- **Libraries** (all pinned exact in `[workspace.dependencies]`): `rsa =0.9.10` (latest stable; 0.10 is rc) only for the throwaway dev key pair (`generate_key_pair`) and as the backend `jsonwebtoken` uses; `jsonwebtoken` now `default-features = false` + `rust_crypto, use_pem` (v10+ needs a backend; `aws_lc_rs` needs a C toolchain); `sha2 =0.11.1`, `hmac =0.13.0` (RustCrypto, digests). PostHog has no official stable Rust client in use, so a small client over `reqwest` (`POST <host>/batch/`, queue + batches + flush on `close`) as the ticket says.
- **Outside Files owned**: `Cargo.toml` pins above; `kernel/config/src/validate.rs` now refuses the sample JWT public key in production (the RB-1.5 note; string compare as Go, so no sha2 needed in config); `Cargo.lock`.
- **Plan branch fix (coordinator)**: `origin/plan/rb-1` had `async-trait` pinned twice (`=0.1.89`, `=0.1.92`: duplicate key) and `futures-util =0.3.31`, which sqlx 0.9 refuses (`^0.3.32`). The merge keeps `async-trait =0.1.92` (storage's `#[async_trait]` fails clippy `-D warnings` on 0.1.89) and `futures-util =0.3.34`; `Cargo.lock` regenerated.
- **Differences from Go**: no OTLP tracing (no OTel crate in the plan; `OTEL_EXPORTER_OTLP_ENDPOINT` ignored); the audit writer takes the request id in `AuditEvent.request_id` (no request-context global); `AuditWriter::write` takes `&mut Tx`, so `MemoryAuditWriter` also needs one (it ignores it). Boot wiring (RB-1.15): if both JWT keys are empty outside production call `generate_key_pair()`; `init_logging(LogOptions::for_env(level, production))`; hold `SentryGuard`; `SentryHttpLayer` + `NewSentryLayer` on the router; build `PostHog` only with a key, else `NoopAnalytics`; Argon2 calls belong in `spawn_blocking`.
- **Tests needed** (skipped stubs in `rb_infra_security`, `rb_infra_audit`, `rb_infra_observability` `src/lib.rs`): unit — JWT go-interop, invalid/expired tokens, verify-only; argon2id Go-interop, malformed hash; AES-GCM Go-interop and errors; digests vs Go. Integration (DB) — audit write joins/rolls back with the Tx, hashes, row shape vs Go. Integration (mock HTTP) — PostHog batching and flush. Unit — log level/format, sentry defaults, capture never blocks. Config unit — production refuses the sample JWT key.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 7m: rb_infra_security (jwt RS256, argon2id, aes-gcm, hmac/sha256, dev keys), rb_infra_audit (Tx writer, postgres+memory), rb_infra_observability (tracing, sentry, PostHog); Go-compat verified; sample JWT key refused in config
