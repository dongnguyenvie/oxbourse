-- Paper accounts (PAP-1): one row per member who touched the faucet. The funds themselves are
-- ledger accounts of book `paper` (LED-1); this row only holds the 24 h cooldown and the
-- counters that make idempotency keys of the faucet entries. No cross-module foreign keys (ENG-129).

CREATE TABLE "paper_accounts" (
    "user_id" UUID NOT NULL,
    "last_claimed_at" TIMESTAMPTZ(6),
    "claims" INTEGER NOT NULL DEFAULT 0,
    "resets" INTEGER NOT NULL DEFAULT 0,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "paper_accounts_pkey" PRIMARY KEY ("user_id"),
    CONSTRAINT "paper_accounts_counters" CHECK ("claims" >= 0 AND "resets" >= 0)
);
