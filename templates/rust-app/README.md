# rust-app template

Minimal, self-contained Rust + Vue 3 app scaffold (no business logic), separate from the
monorepo's `apps/*`. Copy this folder to start a new single-binary app.

```
crates/core    framework-free types + config (no axum)
crates/server  axum router (/api/health) + embedded UI (rust-embed) + clap CLI → binary `app`
ui/            Vite + Vue 3 + TS + Tailwind 4: src/{components,pages,api}
```

Needs Rust stable, Node 24, [just](https://github.com/casey/just).

| Command | Does |
|---|---|
| `just dev` | API on :8080 + Vite on :5173 (proxies `/api`) |
| `just build` | builds `ui/dist`, then the release binary that embeds it |
| `just test` | `cargo test --workspace` |
| `just lint` | rustfmt, clippy `-D warnings`, `vue-tsc` |

Run: `./target/release/app serve --addr 0.0.0.0:8080` (or `APP_ADDR`). Unknown non-`/api` paths
fall back to `index.html` for client routing. The binary builds without `ui/dist`
(`allow_missing`) and then answers `/` with a hint. CI: `.github/workflows/rust-app-template.yml`.
Sources borrowed from: `docs/REFERENCES.md`.
