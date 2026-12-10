#!/usr/bin/env bash
# Starts the demo exchange API on :7001: one process (oxb_bin_single) with a recorded price feed,
# the market-maker bot and the demo faucet. Local use only.
#
# Needs the dev services (`docker compose -f docker-compose.dev.yml up -d`) and
# `pnpm install && pnpm generate`. Set ADMIN_EMAIL and ADMIN_PASSWORD (12+ characters) before the
# first run to get an admin account. Details: docs/getting-started.md.
set -euo pipefail

cd "$(dirname "$0")/../apps/rust-api"

[ -f .env ] || cp .env.example .env

# A local encryption key, kept in the gitignored .env so it survives a restart.
if [ -z "${APP_ENCRYPTION_KEY:-}" ] && grep -q '^APP_ENCRYPTION_KEY=$' .env; then
  sed -i.bak "s|^APP_ENCRYPTION_KEY=$|APP_ENCRYPTION_KEY=$(openssl rand -base64 32)|" .env
  rm .env.bak
fi

export DEMO_FAUCET_ENABLED=true
export MM_ENABLED=true MM_MEMBER_ID=0192a000-0000-7000-8000-0000000000aa MM_MAX_ORDERS_PER_SEC=100
export MARKET_FEED=replay MARKET_REPLAY_FILE="$PWD/crates/infra/feeds/fixtures/demo.jsonl"
# The engine log must outlive the process, as the orders in Postgres do: with the in-memory log a
# second run starts the books at sequence 1 again and no order is accepted (EXC-21, EXC-24).
export EVENTLOG_DRIVER=jetstream NATS_URL="${NATS_URL:-nats://localhost:4222}"

cargo run -p oxb_bin_cli -- migrate up
cargo run -p oxb_bin_cli -- seed
exec cargo run -p oxb_bin_single -- --mm-bot
