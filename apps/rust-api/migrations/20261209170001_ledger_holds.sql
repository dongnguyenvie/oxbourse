-- ledger_holds (LED-10, LED-11), OXB-3.3: a hold reserves a member's funds by an entry from its
-- `available` account to its `locked` account; it is closed exactly once, by a release (locked back
-- to available) or a capture (locked to another account). No member id here: the accounts carry it.
CREATE TYPE "ledger_hold_status" AS ENUM ('open', 'released', 'captured');

CREATE TABLE "ledger_holds" (
    "id" UUID NOT NULL,
    "available_account_id" UUID NOT NULL,
    "locked_account_id" UUID NOT NULL,
    "amount" NUMERIC(39, 0) NOT NULL,
    "status" "ledger_hold_status" NOT NULL DEFAULT 'open',
    "place_entry_id" UUID NOT NULL,
    "close_entry_id" UUID,
    "reference" TEXT,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "closed_at" TIMESTAMPTZ(6),
    CONSTRAINT "ledger_holds_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "ledger_holds_amount_positive" CHECK ("amount" > 0),
    CONSTRAINT "ledger_holds_closed" CHECK (("status" = 'open') = ("close_entry_id" IS NULL AND "closed_at" IS NULL)),
    CONSTRAINT "ledger_holds_available_fkey" FOREIGN KEY ("available_account_id") REFERENCES "ledger_accounts" ("id"),
    CONSTRAINT "ledger_holds_locked_fkey" FOREIGN KEY ("locked_account_id") REFERENCES "ledger_accounts" ("id")
);
CREATE INDEX "ledger_holds_open_idx" ON "ledger_holds" ("locked_account_id") WHERE "status" = 'open';
