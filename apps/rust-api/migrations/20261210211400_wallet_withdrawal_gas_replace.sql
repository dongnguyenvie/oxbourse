-- Withdrawal gas and staff replacement (WAL-22, WAL-25), OXB-15.9: the fees a withdrawal is
-- signed with, the gas its mined transaction paid and the ledger entry that posted it, and the
-- hashes a staff replacement superseded (any of them may be the one mined).
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
ALTER TABLE "wallet_withdrawals"
    ADD COLUMN "gas_limit" BIGINT,
    ADD COLUMN "max_priority_fee_per_gas" NUMERIC(39, 0),
    ADD COLUMN "max_fee_per_gas" NUMERIC(39, 0),
    ADD COLUMN "replaced_tx_hashes" TEXT[] NOT NULL DEFAULT '{}',
    ADD COLUMN "gas_fee" NUMERIC(39, 0),
    ADD COLUMN "gas_entry_id" UUID,
    ADD CONSTRAINT "wallet_withdrawals_fees" CHECK (
        ("gas_limit" IS NULL OR "gas_limit" > 0)
        AND ("max_fee_per_gas" IS NULL OR "max_fee_per_gas" > 0)
        AND ("max_priority_fee_per_gas" IS NULL OR "max_priority_fee_per_gas" >= 0)
        AND ("gas_fee" IS NULL OR "gas_fee" >= 0)
        AND ("gas_entry_id" IS NULL OR "gas_fee" IS NOT NULL)
    );
