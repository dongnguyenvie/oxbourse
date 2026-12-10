# syntax=docker/dockerfile:1
# Build context: the repository root (`docker build -f apps/web/Dockerfile .`). Builds the Nuxt app
# (member app, legal pages, admin console; port 3001). Its service layer is generated from
# `apps/rust-api/openapi.yaml`, which is not in git (ENG-545): the `openapi` stage writes it from
# the API's own code, so a fresh checkout builds the image with no `pnpm generate` first.

# The mail templates the API binary embeds (ENG-601): the cli does not build without them.
FROM node:24.22.1-slim AS email
RUN corepack enable && corepack prepare pnpm@10.34.8 --activate
WORKDIR /repo
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml .npmrc ./
COPY packages/typescript-config packages/typescript-config
COPY packages/eslint-config packages/eslint-config
COPY packages/jest-config packages/jest-config
COPY packages/email packages/email
# --ignore-scripts: the root `prepare` installs git hooks (scripts/install-hooks.mjs), not in
# this context and of no use in an image.
RUN pnpm install --frozen-lockfile --ignore-scripts --filter "@repo/email..."
RUN pnpm --filter @repo/email build && pnpm --filter @repo/email export:rust

# The contract, written by the API (ENG-592): `oxb_bin_cli openapi` needs no database.
FROM rust:slim AS openapi
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config cmake && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY apps/rust-api .
RUN rm -rf crates/infra/mailer/templates/gen
COPY --from=email /repo/apps/rust-api/crates/infra/mailer/templates/gen crates/infra/mailer/templates/gen
RUN cargo run -q -p oxb_bin_cli -- openapi > openapi.yaml && test -s openapi.yaml

FROM node:24.22.1-slim AS builder
RUN corepack enable && corepack prepare pnpm@10.34.8 --activate
WORKDIR /repo
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml .npmrc ./
COPY packages/typescript-config packages/typescript-config
COPY packages/eslint-config packages/eslint-config
COPY packages/core packages/core
COPY apps/web apps/web
RUN pnpm install --frozen-lockfile --ignore-scripts --filter "web..."
COPY --from=openapi /app/openapi.yaml apps/rust-api/openapi.yaml
# `build` runs the Orval generation (api:generate) on the contract above, then `nuxt build`.
RUN pnpm --filter @repo/core build && pnpm --filter web build

FROM node:24.22.1-slim
WORKDIR /app
COPY --from=builder /repo/apps/web/.output .output
ENV HOST=0.0.0.0 PORT=3001 NODE_ENV=production
EXPOSE 3001
CMD ["node", ".output/server/index.mjs"]
