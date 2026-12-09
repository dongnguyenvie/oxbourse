-- Demo faucet (faucet.md FCT-4, FCT-11, FCT-24), OXB-11.1: the `faucet` ledger entry kind, the
-- grants that mirror each faucet entry and the staff pause switch. No cross-module foreign keys
-- (ENG-129): `user_id`, `asset_id`, `granted_by` and `entry_id` are bare uuids. Ids (UUID v7) are
-- set by the API. Never edit this file once it is applied (ENG-400): a later change is a new
-- migration.

-- LED-2: a demo top-up from `system:faucet` (FCT-11). The new value is not used in this file.
ALTER TYPE "ledger_entry_kind" ADD VALUE IF NOT EXISTS 'faucet';

-- faucet_grants: one per faucet entry (FCT-10, FCT-20). `amount` is ledger minor units of the
-- asset; `source` is the core enum FaucetGrantSource; a member's key is unique among its own
-- top-ups, a staff member's among its grants.
CREATE TABLE "faucet_grants" (
    "id" UUID NOT NULL,
    "user_id" UUID NOT NULL,
    "asset_id" UUID NOT NULL,
    "asset_code" TEXT NOT NULL,
    "amount" NUMERIC(39, 0) NOT NULL,
    "source" TEXT NOT NULL,
    "granted_by" UUID,
    "idempotency_key" TEXT NOT NULL,
    "entry_id" UUID NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "faucet_grants_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "faucet_grants_amount_positive" CHECK ("amount" > 0),
    CONSTRAINT "faucet_grants_source" CHECK (
        ("source" = 'MEMBER' AND "granted_by" IS NULL)
        OR ("source" = 'STAFF' AND "granted_by" IS NOT NULL)
    ),
    CONSTRAINT "faucet_grants_key_length" CHECK (char_length("idempotency_key") BETWEEN 1 AND 128)
);
CREATE UNIQUE INDEX "faucet_grants_member_key"
    ON "faucet_grants" ("user_id", "idempotency_key") WHERE "source" = 'MEMBER';
CREATE UNIQUE INDEX "faucet_grants_staff_key"
    ON "faucet_grants" ("granted_by", "idempotency_key") WHERE "source" = 'STAFF';
CREATE UNIQUE INDEX "faucet_grants_entry_key" ON "faucet_grants" ("entry_id");
-- The member's daily cap (FCT-10).
CREATE INDEX "faucet_grants_member_day_idx" ON "faucet_grants" ("user_id", "asset_id", "created_at");

-- faucet_settings: the single row of the staff pause switch (FCT-4).
CREATE TABLE "faucet_settings" (
    "id" SMALLINT NOT NULL DEFAULT 1,
    "paused" BOOLEAN NOT NULL DEFAULT false,
    "updated_by" UUID,
    "updated_at" TIMESTAMPTZ(6),
    CONSTRAINT "faucet_settings_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "faucet_settings_single" CHECK ("id" = 1)
);
INSERT INTO "faucet_settings" ("id", "paused") VALUES (1, false);
