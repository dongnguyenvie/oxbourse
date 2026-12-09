-- Withdrawal signing path (WAL-22, WAL-25, WAL-32), OXB-6.6: the per-hot-wallet nonce allocator
-- and the signed transaction of a withdrawal, stored before it is broadcast.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

-- wallet_nonces: the next nonce of each sending address per chain (WAL-25). A signer locks the
-- row `FOR UPDATE` while it signs, so nonces are allocated one at a time and never twice; the row
-- starts at the address's pending transaction count read from the node.
CREATE TABLE "wallet_nonces" (
    "chain_id" BIGINT NOT NULL,
    "address" TEXT NOT NULL,
    "next_nonce" BIGINT NOT NULL,
    "updated_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "wallet_nonces_pkey" PRIMARY KEY ("chain_id", "address"),
    CONSTRAINT "wallet_nonces_address" CHECK ("address" ~ '^0x[0-9a-f]{40}$'),
    CONSTRAINT "wallet_nonces_next" CHECK ("next_nonce" >= 0)
);

-- The signed transaction of a withdrawal (WAL-25): written with its nonce in the transaction that
-- moves the withdrawal to `signing`, before any broadcast; a retry sends these bytes again.
ALTER TABLE "wallet_withdrawals"
    ADD COLUMN "from_address" TEXT,
    ADD COLUMN "nonce" BIGINT,
    ADD COLUMN "tx_hash" TEXT,
    ADD COLUMN "signed_tx" TEXT,
    ADD COLUMN "signed_at" TIMESTAMPTZ(6),
    ADD COLUMN "broadcast_at" TIMESTAMPTZ(6),
    ADD COLUMN "broadcast_attempts" INTEGER NOT NULL DEFAULT 0,
    ADD COLUMN "last_broadcast_error" TEXT,
    ADD COLUMN "mined_block" BIGINT,
    ADD COLUMN "confirmed_at" TIMESTAMPTZ(6),
    ADD COLUMN "capture_entry_id" UUID,
    ADD CONSTRAINT "wallet_withdrawals_signed" CHECK (
        ("tx_hash" IS NULL) = ("signed_tx" IS NULL)
        AND ("tx_hash" IS NULL) = ("nonce" IS NULL)
        AND ("tx_hash" IS NULL) = ("from_address" IS NULL)
        AND ("tx_hash" IS NULL OR "tx_hash" ~ '^0x[0-9a-f]{64}$')
        AND ("status" NOT IN ('signing', 'broadcast', 'confirmed') OR "tx_hash" IS NOT NULL)
    );

-- One withdrawal per nonce of a sending address (WAL-25): a nonce is never handed out twice.
CREATE UNIQUE INDEX "wallet_withdrawals_nonce_key"
    ON "wallet_withdrawals" ("chain_id", "from_address", "nonce") WHERE "nonce" IS NOT NULL;
-- A transaction hash belongs to one withdrawal.
CREATE UNIQUE INDEX "wallet_withdrawals_tx_hash_key"
    ON "wallet_withdrawals" ("tx_hash") WHERE "tx_hash" IS NOT NULL;
