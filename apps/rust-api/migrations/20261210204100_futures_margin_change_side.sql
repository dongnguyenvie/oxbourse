-- The position side of a margin or leverage change (XAP-2, RSK-53), OXB-15.4: a repeated
-- Idempotency-Key with another `positionSide` is `IDEMPOTENCY_CONFLICT`, not the first change.
-- Rows written before are one-way changes (`both`).
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

ALTER TABLE "futures_margin_changes"
    ADD COLUMN "position_side" TEXT NOT NULL DEFAULT 'both',
    ADD CONSTRAINT "futures_margin_changes_side" CHECK ("position_side" IN ('both', 'long', 'short'));
