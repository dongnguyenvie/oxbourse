-- Four-eyes ledger adjustments (XAD-31, LED-4), OXB-3.10. A staff member requests an adjustment of
-- one member wallet; a second staff member approves it, which posts one balanced `adjustment`
-- entry between the member's `available` account and the system account `adjustment`, or rejects
-- it. The request row is the four-eyes record; the posted entry is append-only like any other.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

CREATE TYPE "ledger_adjustment_status" AS ENUM ('pending', 'approved', 'rejected');

CREATE TABLE "ledger_adjustments" (
    "id" UUID NOT NULL,
    -- The member whose wallet is adjusted (users module; no cross-module foreign key, ENG-129).
    "owner_user_id" UUID NOT NULL,
    "asset_id" UUID NOT NULL,
    "book" "ledger_book" NOT NULL,
    "wallet_type" "ledger_wallet_type" NOT NULL,
    -- `credit` raises the member's available balance, `debit` lowers it.
    "side" "ledger_side" NOT NULL,
    "amount" NUMERIC(39, 0) NOT NULL,
    "reason" TEXT NOT NULL,
    "status" "ledger_adjustment_status" NOT NULL DEFAULT 'pending',
    -- Staff accounts (admin module).
    "requested_by" UUID NOT NULL,
    "decided_by" UUID,
    "decision_note" TEXT,
    "entry_id" UUID,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "decided_at" TIMESTAMPTZ(6),
    CONSTRAINT "ledger_adjustments_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "ledger_adjustments_asset_fkey" FOREIGN KEY ("asset_id") REFERENCES "assets" ("id"),
    CONSTRAINT "ledger_adjustments_amount_positive" CHECK ("amount" > 0),
    CONSTRAINT "ledger_adjustments_reason" CHECK (length("reason") BETWEEN 1 AND 500),
    CONSTRAINT "ledger_adjustments_four_eyes" CHECK ("decided_by" IS NULL OR "decided_by" <> "requested_by"),
    CONSTRAINT "ledger_adjustments_decided" CHECK (
        ("status" = 'pending' AND "decided_by" IS NULL AND "decided_at" IS NULL AND "entry_id" IS NULL)
        OR ("status" = 'approved' AND "decided_by" IS NOT NULL AND "decided_at" IS NOT NULL AND "entry_id" IS NOT NULL)
        OR ("status" = 'rejected' AND "decided_by" IS NOT NULL AND "decided_at" IS NOT NULL AND "entry_id" IS NULL)
    )
);
CREATE INDEX "ledger_adjustments_created_idx" ON "ledger_adjustments" ("created_at" DESC, "id" DESC);
CREATE INDEX "ledger_adjustments_pending_idx" ON "ledger_adjustments" ("created_at" DESC, "id" DESC)
    WHERE "status" = 'pending';
CREATE INDEX "ledger_adjustments_owner_idx" ON "ledger_adjustments" ("owner_user_id");
