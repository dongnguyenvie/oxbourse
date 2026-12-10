-- Wallet: text enum columns with a CHECK (ENG-104 money-table exception, ENG-402), OXB-15.11. The
-- native Postgres enums of the withdrawals, deposits and sweeps become `text` columns with a CHECK
-- over the values of `WithdrawalStatus` (`packages/core`) and the module's `DepositStatus`,
-- `SweepKind` and `SweepStatus`.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

-- Objects that compare an enum column with a literal are dropped here and recreated after the
-- column change, with the same definitions.
ALTER TABLE "wallet_withdrawals" DROP CONSTRAINT "wallet_withdrawals_closed";
ALTER TABLE "wallet_withdrawals" DROP CONSTRAINT "wallet_withdrawals_signed";
ALTER TABLE "wallet_deposits" DROP CONSTRAINT "wallet_deposits_credited";
ALTER TABLE "wallet_sweeps" DROP CONSTRAINT "wallet_sweeps_closed";
DROP INDEX "wallet_deposits_pending_idx";
DROP INDEX "wallet_deposits_credited_idx";
DROP INDEX "wallet_deposits_unswept_idx";
DROP INDEX "wallet_sweeps_open_key";
DROP INDEX "wallet_sweeps_open_idx";

ALTER TABLE "wallet_withdrawals" ALTER COLUMN "status" TYPE TEXT USING "status"::text;
ALTER TABLE "wallet_withdrawals" ADD CONSTRAINT "wallet_withdrawals_status_values" CHECK (
    "status" IN ('requested', 'approved', 'signing', 'broadcast', 'confirmed', 'rejected', 'failed')
);
ALTER TABLE "wallet_deposits" ALTER COLUMN "status" TYPE TEXT USING "status"::text;
ALTER TABLE "wallet_deposits" ADD CONSTRAINT "wallet_deposits_status_values"
    CHECK ("status" IN ('seen', 'credited', 'below_minimum', 'dropped'));
ALTER TABLE "wallet_sweeps" ALTER COLUMN "kind" TYPE TEXT USING "kind"::text;
ALTER TABLE "wallet_sweeps" ADD CONSTRAINT "wallet_sweeps_kind_values"
    CHECK ("kind" IN ('sweep', 'gas_top_up'));
ALTER TABLE "wallet_sweeps" ALTER COLUMN "status" TYPE TEXT USING "status"::text;
ALTER TABLE "wallet_sweeps" ADD CONSTRAINT "wallet_sweeps_status_values"
    CHECK ("status" IN ('signed', 'broadcast', 'confirmed', 'failed'));

ALTER TABLE "wallet_withdrawals" ADD CONSTRAINT "wallet_withdrawals_closed" CHECK (
    ("status" IN ('confirmed', 'rejected', 'failed')) = ("closed_at" IS NOT NULL)
);
ALTER TABLE "wallet_withdrawals" ADD CONSTRAINT "wallet_withdrawals_signed" CHECK (
    ("tx_hash" IS NULL) = ("signed_tx" IS NULL)
    AND ("tx_hash" IS NULL) = ("nonce" IS NULL)
    AND ("tx_hash" IS NULL) = ("from_address" IS NULL)
    AND ("tx_hash" IS NULL OR "tx_hash" ~ '^0x[0-9a-f]{64}$')
    AND ("status" NOT IN ('signing', 'broadcast', 'confirmed') OR "tx_hash" IS NOT NULL)
);
ALTER TABLE "wallet_deposits" ADD CONSTRAINT "wallet_deposits_credited" CHECK (
    ("status" = 'credited') = ("ledger_entry_id" IS NOT NULL AND "credited_at" IS NOT NULL)
);
ALTER TABLE "wallet_sweeps" ADD CONSTRAINT "wallet_sweeps_closed" CHECK (
    ("status" IN ('confirmed', 'failed')) = ("closed_at" IS NOT NULL)
);
CREATE INDEX "wallet_deposits_pending_idx" ON "wallet_deposits" ("chain_id", "block_number")
    WHERE "status" = 'seen';
CREATE INDEX "wallet_deposits_credited_idx" ON "wallet_deposits" ("user_id", "asset_id", "credited_at" DESC)
    WHERE "status" = 'credited';
CREATE INDEX "wallet_deposits_unswept_idx" ON "wallet_deposits" ("chain_id", lower("to_address"))
    WHERE "status" = 'credited' AND "swept_at" IS NULL;
CREATE UNIQUE INDEX "wallet_sweeps_open_key" ON "wallet_sweeps" ("chain_id", "deposit_address")
    WHERE "status" IN ('signed', 'broadcast');
CREATE INDEX "wallet_sweeps_open_idx" ON "wallet_sweeps" ("chain_id", "id")
    WHERE "status" IN ('signed', 'broadcast');

DROP TYPE "wallet_withdrawal_status";
DROP TYPE "wallet_deposit_status";
DROP TYPE "wallet_sweep_kind";
DROP TYPE "wallet_sweep_status";
