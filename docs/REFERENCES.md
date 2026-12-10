# References for `templates/rust-app`

<!-- check:docs absent: crates/goose crates/goose-cli apps/cli -->

Shallow clones (2026-11-24), read only, none of their code run or copied verbatim.

## aaif-goose/goose (Rust agent, Electron UI)
- Crates: root `Cargo.toml` `[workspace] members = ["crates/*"]` + `[workspace.package]` /
  `[workspace.dependencies]`; library crate `crates/goose` (agents, config, providers) and a thin
  binary crate `crates/goose-cli` (`main.rs`, `cli.rs`, `commands/`); test helpers in
  `crates/goose-test*`.
- Server/UI boundary: UI lives apart in `ui/` (`ui/desktop` Electron + Vite, own pnpm workspace);
  it talks to the Rust side over a process/HTTP protocol, never imports Rust code.
- Config: `rust-toolchain.toml`, `clippy.toml`, `deny.toml` at root; `[workspace.lints]`.
- Tasks: root `Justfile` (`default: just --list`, `check-everything` = fmt + clippy `-D warnings`
  + UI lint, `release-binary`).
- CI: `.github/workflows/ci.yml` with a changed-files gate, separate jobs for `cargo fmt --check`,
  build+test, and the UI packages.

## deepseek-ai/deepseek-harness (TS agent harness, native Rust addons)
- Layout: pnpm monorepo `apps/{cli,web,desktop,...}` + `packages/*` (one concern each); Rust only
  under `native/system/` with per-platform packages (`darwin-arm64`, `linux-x64`, ...).
- Server/UI boundary: `apps/web` is a Vite app (`index.html`, `vite.config.ts`, `src/main.ts`)
  that only calls the host API; `apps/cli` hosts it.
- Tasks: a short root `Makefile` that only aliases package scripts (`build`, `dev-web`, `help`).
- Tests: vitest configs split by kind (`vitest.config.ts`, `vitest.e2e.config.ts`, ...).
- CI: `ci.yml` = frozen-lockfile install, then static checks and sharded tests; many release flows.

## tauri-apps/create-tauri-app (template generator)
- `templates/template-vue-ts`: `index.html`, `src/`, `vite.config.ts`, `tsconfig.json` +
  `tsconfig.node.json`; Vue 3 + TS shape used as the UI baseline.
- Templates live in `templates/<name>` with a test workflow (`templates-test.yml`) per template.

## Borrowed into this scaffold
| From | What |
|---|---|
| goose | `crates/*` glob workspace with `[workspace.package]`/`[workspace.dependencies]`; lib crate + thin binary; `rust-toolchain.toml`; `justfile` with `default: --list` and lint = fmt + clippy `-D warnings` + UI check; separate `ui/` dir |
| deepseek-harness | UI as a standalone Vite app that only knows the HTTP API (`src/api/`); task runner kept to thin aliases |
| create-tauri-app | Vue 3 + TS Vite file set; self-contained `templates/<name>` with its own path-scoped CI |

## Decisions (YAGNI)
- `core` + `server` only; the CLI is a clap subcommand in the server binary (no `cli` crate).
- `core` has no axum/tokio: types + env config only.
- UI embedded with `rust-embed` (`allow_missing`), one binary to ship; dev uses the Vite proxy.
- npm (not the root pnpm workspace) so the folder can be copied out alone.
- No router, state store, DB, auth, or OpenAPI codegen.
