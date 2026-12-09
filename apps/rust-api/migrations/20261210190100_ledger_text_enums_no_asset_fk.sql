-- Ledger: no cross-module foreign key to assets, and text enum columns with a CHECK (ENG-104).
-- ENG-129, ENG-593: assets and ledger are separate modules, so `ledger_adjustments.asset_id` is a bare
-- uuid like every other ledger asset column. ENG-104 (money-table exception): the ledger's native
-- Postgres enums become `text` columns with a CHECK over the values of the module's Rust enum, so the
-- database still guards money rows and the Rust enum stays the one definition of the value set.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

ALTER TABLE "ledger_adjustments" DROP CONSTRAINT "ledger_adjustments_asset_fkey";

-- Objects that compare an enum column with a literal are dropped here and recreated after the
-- column change, with the same definitions.
ALTER TABLE "ledger_entries" DROP CONSTRAINT "ledger_entries_reversal";
ALTER TABLE "ledger_holds" DROP CONSTRAINT "ledger_holds_closed";
ALTER TABLE "ledger_reconciliation_runs" DROP CONSTRAINT "ledger_reconciliation_runs_requested_by";
ALTER TABLE "ledger_adjustments" DROP CONSTRAINT "ledger_adjustments_decided";
DROP INDEX "ledger_holds_open_idx";
DROP INDEX "ledger_holds_open_reference_idx";
DROP INDEX "ledger_adjustments_pending_idx";

ALTER TABLE "ledger_accounts" ALTER COLUMN "book" TYPE TEXT USING "book"::text;
ALTER TABLE "ledger_accounts" ADD CONSTRAINT "ledger_accounts_book_values" CHECK ("book" IN ('real', 'paper'));
ALTER TABLE "ledger_accounts" ALTER COLUMN "wallet_type" TYPE TEXT USING "wallet_type"::text;
ALTER TABLE "ledger_accounts" ADD CONSTRAINT "ledger_accounts_wallet_type_values" CHECK ("wallet_type" IN ('spot', 'futures', 'binary', 'funding'));
ALTER TABLE "ledger_accounts" ALTER COLUMN "sub_balance" TYPE TEXT USING "sub_balance"::text;
ALTER TABLE "ledger_accounts" ADD CONSTRAINT "ledger_accounts_sub_balance_values" CHECK ("sub_balance" IN ('available', 'locked'));
ALTER TABLE "ledger_accounts" ALTER COLUMN "normal_side" TYPE TEXT USING "normal_side"::text;
ALTER TABLE "ledger_accounts" ADD CONSTRAINT "ledger_accounts_normal_side_values" CHECK ("normal_side" IN ('debit', 'credit'));
ALTER TABLE "ledger_entries" ALTER COLUMN "kind" TYPE TEXT USING "kind"::text;
ALTER TABLE "ledger_entries" ADD CONSTRAINT "ledger_entries_kind_values" CHECK ("kind" IN ('deposit', 'withdrawal', 'transfer', 'trade', 'fee', 'binary_stake', 'binary_payout', 'funding', 'liquidation', 'insurance', 'adjustment'));
ALTER TABLE "ledger_postings" ALTER COLUMN "side" TYPE TEXT USING "side"::text;
ALTER TABLE "ledger_postings" ADD CONSTRAINT "ledger_postings_side_values" CHECK ("side" IN ('debit', 'credit'));
ALTER TABLE "ledger_holds" ALTER COLUMN "status" DROP DEFAULT;
ALTER TABLE "ledger_holds" ALTER COLUMN "status" TYPE TEXT USING "status"::text;
ALTER TABLE "ledger_holds" ALTER COLUMN "status" SET DEFAULT 'open';
ALTER TABLE "ledger_holds" ADD CONSTRAINT "ledger_holds_status_values" CHECK ("status" IN ('open', 'released', 'captured'));
ALTER TABLE "ledger_idempotency_keys" ALTER COLUMN "book" TYPE TEXT USING "book"::text;
ALTER TABLE "ledger_idempotency_keys" ADD CONSTRAINT "ledger_idempotency_keys_book_values" CHECK ("book" IN ('real', 'paper'));
ALTER TABLE "ledger_reconciliation_runs" ALTER COLUMN "trigger" TYPE TEXT USING "trigger"::text;
ALTER TABLE "ledger_reconciliation_runs" ADD CONSTRAINT "ledger_reconciliation_runs_trigger_values" CHECK ("trigger" IN ('schedule', 'staff'));
ALTER TABLE "ledger_reconciliation_runs" ALTER COLUMN "status" DROP DEFAULT;
ALTER TABLE "ledger_reconciliation_runs" ALTER COLUMN "status" TYPE TEXT USING "status"::text;
ALTER TABLE "ledger_reconciliation_runs" ALTER COLUMN "status" SET DEFAULT 'queued';
ALTER TABLE "ledger_reconciliation_runs" ADD CONSTRAINT "ledger_reconciliation_runs_status_values" CHECK ("status" IN ('queued', 'running', 'ok', 'drift', 'failed'));
ALTER TABLE "ledger_reconciliation_drifts" ALTER COLUMN "check" TYPE TEXT USING "check"::text;
ALTER TABLE "ledger_reconciliation_drifts" ADD CONSTRAINT "ledger_reconciliation_drifts_check_values" CHECK ("check" IN ('book_net', 'balance_cache', 'locked_holds'));
ALTER TABLE "ledger_reconciliation_drifts" ALTER COLUMN "book" TYPE TEXT USING "book"::text;
ALTER TABLE "ledger_reconciliation_drifts" ADD CONSTRAINT "ledger_reconciliation_drifts_book_values" CHECK ("book" IN ('real', 'paper'));
ALTER TABLE "ledger_adjustments" ALTER COLUMN "book" TYPE TEXT USING "book"::text;
ALTER TABLE "ledger_adjustments" ADD CONSTRAINT "ledger_adjustments_book_values" CHECK ("book" IN ('real', 'paper'));
ALTER TABLE "ledger_adjustments" ALTER COLUMN "wallet_type" TYPE TEXT USING "wallet_type"::text;
ALTER TABLE "ledger_adjustments" ADD CONSTRAINT "ledger_adjustments_wallet_type_values" CHECK ("wallet_type" IN ('spot', 'futures', 'binary', 'funding'));
ALTER TABLE "ledger_adjustments" ALTER COLUMN "side" TYPE TEXT USING "side"::text;
ALTER TABLE "ledger_adjustments" ADD CONSTRAINT "ledger_adjustments_side_values" CHECK ("side" IN ('debit', 'credit'));
ALTER TABLE "ledger_adjustments" ALTER COLUMN "status" DROP DEFAULT;
ALTER TABLE "ledger_adjustments" ALTER COLUMN "status" TYPE TEXT USING "status"::text;
ALTER TABLE "ledger_adjustments" ALTER COLUMN "status" SET DEFAULT 'pending';
ALTER TABLE "ledger_adjustments" ADD CONSTRAINT "ledger_adjustments_status_values" CHECK ("status" IN ('pending', 'approved', 'rejected'));

ALTER TABLE "ledger_entries" ADD CONSTRAINT "ledger_entries_reversal"
    CHECK ("reverses_entry_id" IS NULL OR "kind" = 'adjustment');
ALTER TABLE "ledger_holds" ADD CONSTRAINT "ledger_holds_closed"
    CHECK (("status" = 'open') = ("close_entry_id" IS NULL AND "closed_at" IS NULL));
ALTER TABLE "ledger_reconciliation_runs" ADD CONSTRAINT "ledger_reconciliation_runs_requested_by"
    CHECK (("trigger" = 'staff') = ("requested_by" IS NOT NULL));
ALTER TABLE "ledger_adjustments" ADD CONSTRAINT "ledger_adjustments_decided" CHECK (
    ("status" = 'pending' AND "decided_by" IS NULL AND "decided_at" IS NULL AND "entry_id" IS NULL)
    OR ("status" = 'approved' AND "decided_by" IS NOT NULL AND "decided_at" IS NOT NULL AND "entry_id" IS NOT NULL)
    OR ("status" = 'rejected' AND "decided_by" IS NOT NULL AND "decided_at" IS NOT NULL AND "entry_id" IS NULL)
);
CREATE INDEX "ledger_holds_open_idx" ON "ledger_holds" ("locked_account_id") WHERE "status" = 'open';
CREATE INDEX "ledger_holds_open_reference_idx" ON "ledger_holds" ("reference") WHERE "status" = 'open';
CREATE INDEX "ledger_adjustments_pending_idx" ON "ledger_adjustments" ("created_at" DESC, "id" DESC)
    WHERE "status" = 'pending';

DROP TYPE "ledger_book";
DROP TYPE "ledger_wallet_type";
DROP TYPE "ledger_sub_balance";
DROP TYPE "ledger_side";
DROP TYPE "ledger_entry_kind";
DROP TYPE "ledger_hold_status";
DROP TYPE "ledger_adjustment_status";
DROP TYPE "ledger_reconciliation_trigger";
DROP TYPE "ledger_reconciliation_status";
DROP TYPE "ledger_reconciliation_check";
