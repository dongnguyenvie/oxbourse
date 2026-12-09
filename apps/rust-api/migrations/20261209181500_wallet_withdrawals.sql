-- Withdrawals (WAL-20, WAL-21, WAL-26, WAL-28, WAL-29), OXB-6.5: the per-asset withdrawal limits,
-- the member's address whitelist and the withdrawal requests with their approval state. No
-- cross-module foreign keys (ENG-129): `user_id`, `asset_id`, `network_id` and `hold_id` are bare
-- uuids. Ids (UUID v7) are set by the API. Never edit this file once it is applied (ENG-400).

-- Per-asset limits in ledger minor units (WAL-28); null = no limit.
ALTER TABLE "assets"
    ADD COLUMN "withdraw_daily_limit" NUMERIC(39, 0),
    ADD COLUMN "withdraw_review_threshold" NUMERIC(39, 0),
    ADD COLUMN "withdraw_dual_threshold" NUMERIC(39, 0),
    ADD CONSTRAINT "assets_withdraw_limits" CHECK (
        ("withdraw_daily_limit" IS NULL OR "withdraw_daily_limit" >= 0)
        AND ("withdraw_review_threshold" IS NULL OR "withdraw_review_threshold" >= 0)
        AND ("withdraw_dual_threshold" IS NULL OR "withdraw_dual_threshold" >= 0)
    );

-- wallet_withdraw_settings: whether the member's whitelist is on (WAL-29).
CREATE TABLE "wallet_withdraw_settings" (
    "user_id" UUID NOT NULL,
    "whitelist_enabled" BOOLEAN NOT NULL DEFAULT false,
    "whitelist_changed_at" TIMESTAMPTZ(6),
    "updated_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "wallet_withdraw_settings_pkey" PRIMARY KEY ("user_id")
);

-- wallet_withdraw_addresses: the member's whitelisted addresses (WAL-29), usable from `usable_at`
-- (24 h after they were added). `address` is EIP-55 checksummed; uniqueness is on its lower case.
CREATE TABLE "wallet_withdraw_addresses" (
    "id" UUID NOT NULL,
    "user_id" UUID NOT NULL,
    "chain_id" BIGINT NOT NULL,
    "address" TEXT NOT NULL,
    "label" TEXT NOT NULL DEFAULT '',
    "usable_at" TIMESTAMPTZ(6) NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "wallet_withdraw_addresses_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "wallet_withdraw_addresses_format" CHECK ("address" ~ '^0x[0-9a-fA-F]{40}$'),
    CONSTRAINT "wallet_withdraw_addresses_label_length" CHECK (char_length("label") <= 64)
);
CREATE UNIQUE INDEX "wallet_withdraw_addresses_member_key"
    ON "wallet_withdraw_addresses" ("user_id", "chain_id", lower("address"));

-- withdrawal states (WAL-21).
CREATE TYPE "wallet_withdrawal_status" AS ENUM (
    'requested', 'approved', 'signing', 'broadcast', 'confirmed', 'rejected', 'failed'
);

-- wallet_withdrawals: one request (WAL-20), its hold (LED-10) and its approval (WAL-21, XAD-30).
-- `amount` and `fee` are ledger minor units of the asset, `chain_amount` the token's base units
-- sent on chain (WAL-3).
CREATE TABLE "wallet_withdrawals" (
    "id" UUID NOT NULL,
    "user_id" UUID NOT NULL,
    "asset_id" UUID NOT NULL,
    "network_id" UUID NOT NULL,
    "chain_id" BIGINT NOT NULL,
    "address" TEXT NOT NULL,
    "amount" NUMERIC(39, 0) NOT NULL,
    "fee" NUMERIC(39, 0) NOT NULL,
    "chain_amount" NUMERIC(78, 0) NOT NULL,
    "hold_id" UUID NOT NULL,
    "idempotency_key" TEXT NOT NULL,
    "status" "wallet_withdrawal_status" NOT NULL,
    "review_required" BOOLEAN NOT NULL,
    "dual_required" BOOLEAN NOT NULL,
    "risk_flags" TEXT[] NOT NULL DEFAULT '{}',
    "first_approver_id" TEXT,
    "first_approved_at" TIMESTAMPTZ(6),
    "approved_by" TEXT,
    "approved_at" TIMESTAMPTZ(6),
    "rejected_by" TEXT,
    "reject_reason" TEXT,
    "failure_reason" TEXT,
    "closed_at" TIMESTAMPTZ(6),
    "created_at" TIMESTAMPTZ(6) NOT NULL,
    "updated_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "wallet_withdrawals_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "wallet_withdrawals_amounts" CHECK ("amount" > 0 AND "fee" >= 0 AND "chain_amount" > 0),
    CONSTRAINT "wallet_withdrawals_address" CHECK ("address" ~ '^0x[0-9a-fA-F]{40}$'),
    CONSTRAINT "wallet_withdrawals_idempotency_key_length" CHECK (char_length("idempotency_key") BETWEEN 1 AND 128),
    CONSTRAINT "wallet_withdrawals_closed" CHECK (
        ("status" IN ('confirmed', 'rejected', 'failed')) = ("closed_at" IS NOT NULL)
    )
);
-- One withdrawal per idempotency key per member (WAL-25, LED-20).
CREATE UNIQUE INDEX "wallet_withdrawals_idempotency_key" ON "wallet_withdrawals" ("user_id", "idempotency_key");
-- The member's history and the daily limit sum (WAL-28).
CREATE INDEX "wallet_withdrawals_member_idx" ON "wallet_withdrawals" ("user_id", "asset_id", "created_at" DESC);
-- The staff queue (XAD-30).
CREATE INDEX "wallet_withdrawals_open_idx" ON "wallet_withdrawals" ("status", "id") WHERE "closed_at" IS NULL;
