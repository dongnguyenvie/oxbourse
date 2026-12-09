-- Reconciliation runs and their drift (LED-50, LED-53), OXB-3.6. A run is read-only over the
-- ledger: it records what it found and never corrects a balance. No member id here: a drift row
-- names the ledger account, which carries the owner.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

CREATE TYPE "ledger_reconciliation_trigger" AS ENUM ('schedule', 'staff');
CREATE TYPE "ledger_reconciliation_status" AS ENUM ('queued', 'running', 'ok', 'drift', 'failed');
CREATE TYPE "ledger_reconciliation_check" AS ENUM ('book_net', 'balance_cache', 'locked_holds');

CREATE TABLE "ledger_reconciliation_runs" (
    "id" UUID NOT NULL,
    "trigger" "ledger_reconciliation_trigger" NOT NULL,
    -- The staff account (admin module) that asked for the run; null for the hourly schedule.
    "requested_by" UUID,
    "status" "ledger_reconciliation_status" NOT NULL DEFAULT 'queued',
    "drift_count" INTEGER NOT NULL DEFAULT 0,
    "error" TEXT,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "started_at" TIMESTAMPTZ(6),
    "finished_at" TIMESTAMPTZ(6),
    CONSTRAINT "ledger_reconciliation_runs_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "ledger_reconciliation_runs_requested_by" CHECK (("trigger" = 'staff') = ("requested_by" IS NOT NULL)),
    CONSTRAINT "ledger_reconciliation_runs_drift_count" CHECK ("drift_count" >= 0)
);
CREATE INDEX "ledger_reconciliation_runs_created_idx" ON "ledger_reconciliation_runs" ("created_at" DESC, "id" DESC);

-- One mismatch of one check: `expected` is what the ledger's postings (or open holds) say,
-- `actual` what is stored or summed, `drift` = actual − expected (minor units, signed).
CREATE TABLE "ledger_reconciliation_drifts" (
    "id" UUID NOT NULL,
    "run_id" UUID NOT NULL,
    "check" "ledger_reconciliation_check" NOT NULL,
    "asset_id" UUID NOT NULL,
    "book" "ledger_book" NOT NULL,
    "account_id" UUID,
    "expected" NUMERIC(39, 0) NOT NULL,
    "actual" NUMERIC(39, 0) NOT NULL,
    "drift" NUMERIC(39, 0) NOT NULL,
    CONSTRAINT "ledger_reconciliation_drifts_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "ledger_reconciliation_drifts_nonzero" CHECK ("drift" <> 0 AND "drift" = "actual" - "expected"),
    CONSTRAINT "ledger_reconciliation_drifts_run_fkey" FOREIGN KEY ("run_id")
        REFERENCES "ledger_reconciliation_runs" ("id") ON DELETE CASCADE,
    CONSTRAINT "ledger_reconciliation_drifts_account_fkey" FOREIGN KEY ("account_id") REFERENCES "ledger_accounts" ("id")
);
CREATE INDEX "ledger_reconciliation_drifts_run_idx" ON "ledger_reconciliation_drifts" ("run_id");
