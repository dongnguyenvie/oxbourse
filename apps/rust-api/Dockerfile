# syntax=docker/dockerfile:1
# Build context: the repository root (`docker build -f apps/rust-api/Dockerfile .`). Builds the api,
# worker and cli binaries. The mail templates are embedded in the binaries at build time (ENG-601):
# the `email` stage builds `packages/email` from the repo lockfile and exports them, so a fresh
# checkout builds the image with no `pnpm generate` first.

FROM node:24.22.1-slim AS email
RUN corepack enable && corepack prepare pnpm@10.34.8 --activate
WORKDIR /repo
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml .npmrc ./
COPY packages/typescript-config packages/typescript-config
COPY packages/eslint-config packages/eslint-config
COPY packages/jest-config packages/jest-config
COPY packages/email packages/email
RUN pnpm install --frozen-lockfile --filter "@repo/email..."
RUN pnpm --filter @repo/email build && pnpm --filter @repo/email export:rust

FROM rust:slim AS chef
RUN cargo install cargo-chef --locked
WORKDIR /app

FROM chef AS planner
COPY apps/rust-api .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config cmake libheif-dev && rm -rf /var/lib/apt/lists/*
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json
COPY apps/rust-api .
# The export of the `email` stage, never a stale copy from the build context.
RUN rm -rf crates/infra/mailer/templates/gen
COPY --from=email /repo/apps/rust-api/crates/infra/mailer/templates/gen crates/infra/mailer/templates/gen
RUN test -s crates/infra/mailer/templates/gen/manifest.json || { \
      echo "mail templates not exported: the email stage wrote no manifest.json (ENG-601)" >&2; \
      exit 1; }
# `heic` belongs to oxb_infra_imageproc, a dependency of the bins: selecting it in the same build
# unifies the feature into the binaries (cargo refuses a feature of a package not selected).
RUN cargo build --release -p oxb_bin_api -p oxb_bin_worker -p oxb_bin_cli -p oxb_infra_imageproc --features oxb_infra_imageproc/heic

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends libheif1 ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/oxb_bin_api /usr/local/bin/api
COPY --from=builder /app/target/release/oxb_bin_worker /usr/local/bin/worker
COPY --from=builder /app/target/release/oxb_bin_cli /usr/local/bin/cli
EXPOSE 7001
ENTRYPOINT ["/usr/local/bin/api"]
