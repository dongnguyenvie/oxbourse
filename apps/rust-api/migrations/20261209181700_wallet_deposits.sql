-- Deposits and the chain watcher (WAL-11, WAL-12, WAL-13), OXB-6.4. A deposit is one transfer to a
-- member's deposit address (WAL-10), keyed by `<chainId>:<txHash>:<logIndex>` (ERC-20) or
-- `<chainId>:<txHash>:native` (native coin) so it is recorded and credited once. The watcher keeps
-- its next block per chain and the hashes of the last 64 blocks it scanned (the reorg window). No
-- cross-module foreign keys (ENG-129): `user_id` and `asset_id` are bare uuids. Never edit this file
-- once it is applied (ENG-400).

CREATE TYPE "wallet_deposit_status" AS ENUM ('seen', 'credited', 'below_minimum', 'dropped');

CREATE TABLE "wallet_deposits" (
    "id" UUID NOT NULL,
    "idempotency_key" TEXT NOT NULL,
    "user_id" UUID NOT NULL,
    "asset_id" UUID NOT NULL,
    "chain_id" BIGINT NOT NULL,
    -- The token contract (lowercase hex), null for the native coin.
    "token_address" TEXT,
    "from_address" TEXT NOT NULL,
    "to_address" TEXT NOT NULL,
    "tx_hash" TEXT NOT NULL,
    -- The log index of an ERC-20 transfer, null for the native coin.
    "log_index" BIGINT,
    "block_number" BIGINT NOT NULL,
    "block_hash" TEXT NOT NULL,
    -- The chain amount in the token's smallest unit, and its ledger amount (WAL-3, truncated).
    "chain_amount" NUMERIC(39, 0) NOT NULL,
    "amount" NUMERIC(39, 0) NOT NULL,
    "status" "wallet_deposit_status" NOT NULL,
    "ledger_entry_id" UUID,
    -- Set when the block of a credited deposit left the canonical chain (WAL-12): an admin alert,
    -- the balance stays until a staff adjustment.
    "reorged_at" TIMESTAMPTZ(6),
    "seen_at" TIMESTAMPTZ(6) NOT NULL,
    "credited_at" TIMESTAMPTZ(6),
    "updated_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "wallet_deposits_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "wallet_deposits_amounts" CHECK ("chain_amount" > 0 AND "amount" >= 0),
    CONSTRAINT "wallet_deposits_credited" CHECK (
        ("status" = 'credited') = ("ledger_entry_id" IS NOT NULL AND "credited_at" IS NOT NULL)
    )
);
CREATE UNIQUE INDEX "wallet_deposits_idempotency_key_key" ON "wallet_deposits" ("idempotency_key");
CREATE INDEX "wallet_deposits_user_id_idx" ON "wallet_deposits" ("user_id", "seen_at" DESC);
CREATE INDEX "wallet_deposits_pending_idx" ON "wallet_deposits" ("chain_id", "block_number")
    WHERE "status" = 'seen';
CREATE INDEX "wallet_deposits_credited_idx" ON "wallet_deposits" ("user_id", "asset_id", "credited_at" DESC)
    WHERE "status" = 'credited';

-- The next block to scan per chain; its row is locked while a tick runs, so ticks never overlap.
CREATE TABLE "wallet_chain_cursors" (
    "chain_id" BIGINT NOT NULL,
    "next_block" BIGINT NOT NULL,
    "updated_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "wallet_chain_cursors_pkey" PRIMARY KEY ("chain_id"),
    CONSTRAINT "wallet_chain_cursors_next_block" CHECK ("next_block" >= 0)
);

-- The reorg window (WAL-12): the hashes of the last 64 scanned blocks per chain.
CREATE TABLE "wallet_chain_blocks" (
    "chain_id" BIGINT NOT NULL,
    "number" BIGINT NOT NULL,
    "hash" TEXT NOT NULL,
    "parent_hash" TEXT NOT NULL,
    CONSTRAINT "wallet_chain_blocks_pkey" PRIMARY KEY ("chain_id", "number")
);
