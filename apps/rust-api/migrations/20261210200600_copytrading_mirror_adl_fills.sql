-- The ADL fills of a lead portfolio the mirroring engine applied (copy-trading.md CPY-26,
-- CPY-27; futures.md RSK-52), OXB-15.6.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

-- copy_mirror_adl_fills: an ADL reduction of the lead portfolio's futures account has no engine
-- event (no shard, seq or event index), so it is outside the per-shard cursors; it is applied to
-- the lead position (and fanned out as a reducing fill keyed `adl:<adlKey>`) once, in the
-- fan-out transaction that writes this row. No foreign key (ENG-129); the portfolio id is not a
-- member id.
CREATE TABLE "copy_mirror_adl_fills" (
    "portfolio_id" UUID NOT NULL,
    "adl_key" TEXT NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "copy_mirror_adl_fills_pkey" PRIMARY KEY ("portfolio_id", "adl_key")
);
