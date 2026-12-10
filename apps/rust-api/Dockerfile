# syntax=docker/dockerfile:1
# Build context: the repository root (`docker build -f apps/rust-api/Dockerfile .`). One image with
# every binary a `DEPLOY_MODE=cluster` deploy runs (EXC-20): api, worker, matching, ledger-writer,
# risk, marketdata, mm-bot and cli. `oxb_bin_binary` and `oxb_bin_wallet` are left out: they only
# idle, and their work runs in the worker. The mail templates are embedded in the binaries at build time (ENG-601):
# the `email` stage builds `packages/email` from the repo lockfile and exports them, so a fresh
# checkout builds the image with no `pnpm generate` first.

FROM node:24.22.1-slim AS email
RUN corepack enable && corepack prepare pnpm@10.34.8 --activate
WORKDIR /repo
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml .npmrc ./
# The root `prepare` script runs on every install; without .git it does nothing.
COPY scripts/install-hooks.mjs scripts/
COPY packages/typescript-config packages/typescript-config
COPY packages/eslint-config packages/eslint-config
COPY packages/jest-config packages/jest-config
COPY packages/email packages/email
RUN pnpm install --frozen-lockfile --filter "@repo/email..."
RUN pnpm --filter @repo/email build && pnpm --filter @repo/email export:rust

# The toolchain of apps/rust-api/rust-toolchain.toml: `cargo chef cook` runs before that file is
# copied, so a floating tag would build the dependencies with another compiler.
FROM rust:1.99.1-slim-trixie AS chef
RUN cargo install cargo-chef --locked
WORKDIR /app

FROM chef AS planner
COPY apps/rust-api .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
# Compile jobs at once (default: every core). The release build of all binaries can exhaust the
# memory of a small Docker VM: `--build-arg CARGO_BUILD_JOBS=2`.
ARG CARGO_BUILD_JOBS=default
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config cmake && rm -rf /var/lib/apt/lists/*
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json
COPY apps/rust-api .
# The export of the `email` stage, never a stale copy from the build context.
RUN rm -rf crates/infra/mailer/templates/gen
COPY --from=email /repo/apps/rust-api/crates/infra/mailer/templates/gen crates/infra/mailer/templates/gen
RUN test -s crates/infra/mailer/templates/gen/manifest.json || { \
      echo "mail templates not exported: the email stage wrote no manifest.json (ENG-601)" >&2; \
      exit 1; }
RUN cargo build --release -p oxb_bin_api -p oxb_bin_worker -p oxb_bin_cli \
      -p oxb_bin_matching -p oxb_bin_ledger_writer -p oxb_bin_risk -p oxb_bin_marketdata \
      -p oxb_bin_mm_bot

FROM debian:trixie-slim
# curl is for the health checks of the compose file.
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/oxb_bin_api /usr/local/bin/api
COPY --from=builder /app/target/release/oxb_bin_worker /usr/local/bin/worker
COPY --from=builder /app/target/release/oxb_bin_cli /usr/local/bin/cli
COPY --from=builder /app/target/release/oxb_bin_matching /usr/local/bin/matching
COPY --from=builder /app/target/release/oxb_bin_ledger_writer /usr/local/bin/ledger-writer
COPY --from=builder /app/target/release/oxb_bin_risk /usr/local/bin/risk
COPY --from=builder /app/target/release/oxb_bin_marketdata /usr/local/bin/marketdata
COPY --from=builder /app/target/release/oxb_bin_mm_bot /usr/local/bin/mm-bot
# Recorded index ticks for MARKET_FEED=replay (MKD-6).
COPY apps/rust-api/crates/infra/feeds/fixtures/demo.jsonl /usr/local/share/oxbourse/demo.jsonl
EXPOSE 7001
ENTRYPOINT ["/usr/local/bin/api"]
