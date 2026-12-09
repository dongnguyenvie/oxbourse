-- Sweeps with gas top-up and the hot wallet limit (WAL-23, WAL-24, WAL-33, WAL-34), OXB-6.7.
-- No cross-module foreign keys (ENG-129): `network_id`, `asset_id` and `gas_entry_id` are bare
-- uuids; no member id is stored (a sweep moves the exchange's coins, never a member balance).
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

-- Per-network thresholds in ledger minor units of the asset (WAL-33, WAL-34); null = off.
ALTER TABLE "asset_networks"
    ADD COLUMN "sweep_min" NUMERIC(39, 0),
    ADD COLUMN "hot_wallet_max" NUMERIC(39, 0),
    ADD CONSTRAINT "asset_networks_sweep_limits" CHECK (
        ("sweep_min" IS NULL OR "sweep_min" > 0)
        AND ("hot_wallet_max" IS NULL OR "hot_wallet_max" >= 0)
    );

CREATE TYPE "wallet_sweep_kind" AS ENUM ('sweep', 'gas_top_up');
CREATE TYPE "wallet_sweep_status" AS ENUM ('signed', 'broadcast', 'confirmed', 'failed');

-- wallet_sweeps: one signed transaction of the sweep path (WAL-33): a sweep from a deposit address
-- to the hot wallet, or a gas top-up from the hot wallet to a deposit address before an ERC-20
-- sweep. The signed bytes are stored before any broadcast, as for a withdrawal (WAL-25).
-- `value` is in the chain's base units of what moves (token units of an ERC-20 sweep, wei
-- otherwise); `gas_fee` is the wei the mined transaction paid, posted as a `fee` entry.
CREATE TABLE "wallet_sweeps" (
    "id" UUID NOT NULL,
    "kind" "wallet_sweep_kind" NOT NULL,
    "status" "wallet_sweep_status" NOT NULL,
    "chain_id" BIGINT NOT NULL,
    -- The network of the deposit swept (for a top-up: the token network it pays gas for).
    "network_id" UUID NOT NULL,
    "asset_id" UUID NOT NULL,
    "deposit_index" BIGINT NOT NULL,
    "deposit_address" TEXT NOT NULL,
    "from_address" TEXT NOT NULL,
    "to_address" TEXT NOT NULL,
    "value" NUMERIC(78, 0) NOT NULL,
    -- The head the balance was read at: deposits up to it are what the sweep moves.
    "balance_block" BIGINT NOT NULL,
    "nonce" BIGINT NOT NULL,
    "gas_limit" BIGINT NOT NULL,
    "max_fee_per_gas" NUMERIC(39, 0) NOT NULL,
    "tx_hash" TEXT NOT NULL,
    "signed_tx" TEXT NOT NULL,
    "broadcast_at" TIMESTAMPTZ(6),
    "broadcast_attempts" INTEGER NOT NULL DEFAULT 0,
    "last_broadcast_error" TEXT,
    "mined_block" BIGINT,
    "gas_fee" NUMERIC(39, 0),
    "gas_entry_id" UUID,
    "created_at" TIMESTAMPTZ(6) NOT NULL,
    "updated_at" TIMESTAMPTZ(6) NOT NULL,
    "closed_at" TIMESTAMPTZ(6),
    CONSTRAINT "wallet_sweeps_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "wallet_sweeps_addresses" CHECK (
        "deposit_address" ~ '^0x[0-9a-f]{40}$'
        AND "from_address" ~ '^0x[0-9a-f]{40}$'
        AND "to_address" ~ '^0x[0-9a-f]{40}$'
    ),
    CONSTRAINT "wallet_sweeps_tx_hash" CHECK ("tx_hash" ~ '^0x[0-9a-f]{64}$'),
    CONSTRAINT "wallet_sweeps_amounts" CHECK (
        "value" >= 0 AND "nonce" >= 0 AND "gas_limit" > 0 AND "max_fee_per_gas" > 0
        AND ("gas_fee" IS NULL OR "gas_fee" >= 0)
    ),
    CONSTRAINT "wallet_sweeps_closed" CHECK (
        ("status" IN ('confirmed', 'failed')) = ("closed_at" IS NOT NULL)
    ),
    CONSTRAINT "wallet_sweeps_index_range" CHECK ("deposit_index" BETWEEN 0 AND 2147483647)
);
-- One transaction per nonce of a sending address, and per hash (WAL-25).
CREATE UNIQUE INDEX "wallet_sweeps_nonce_key" ON "wallet_sweeps" ("chain_id", "from_address", "nonce");
CREATE UNIQUE INDEX "wallet_sweeps_tx_hash_key" ON "wallet_sweeps" ("tx_hash");
-- At most one open transaction per deposit address (WAL-33): a sweep waits for its top-up.
CREATE UNIQUE INDEX "wallet_sweeps_open_key" ON "wallet_sweeps" ("chain_id", "deposit_address")
    WHERE "status" IN ('signed', 'broadcast');
CREATE INDEX "wallet_sweeps_open_idx" ON "wallet_sweeps" ("chain_id", "id")
    WHERE "status" IN ('signed', 'broadcast');

-- The sweep that moved a deposit's coins to the hot wallet (WAL-33); `swept_at` without a sweep
-- marks a deposit whose coins the chain no longer shows at its address.
ALTER TABLE "wallet_deposits"
    ADD COLUMN "sweep_id" UUID,
    ADD COLUMN "swept_at" TIMESTAMPTZ(6);
CREATE INDEX "wallet_deposits_unswept_idx" ON "wallet_deposits" ("chain_id", lower("to_address"))
    WHERE "status" = 'credited' AND "swept_at" IS NULL;

-- wallet_hot_wallet_alerts: an open excursion of the hot wallet above `hot_wallet_max` (WAL-34):
-- raised once when the balance goes above, removed when it is back at or below.
CREATE TABLE "wallet_hot_wallet_alerts" (
    "network_id" UUID NOT NULL,
    "chain_id" BIGINT NOT NULL,
    "balance" NUMERIC(39, 0) NOT NULL,
    "hot_wallet_max" NUMERIC(39, 0) NOT NULL,
    "raised_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "wallet_hot_wallet_alerts_pkey" PRIMARY KEY ("network_id")
);
