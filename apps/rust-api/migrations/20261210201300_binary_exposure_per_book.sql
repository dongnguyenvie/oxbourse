-- binary_rounds keeps its stake and exposure totals per book (BIN-15, BIN-18, PAP-7, EXC-5): the
-- `up_*` / `down_*` columns are the real book's, the new `paper_*` columns the paper book's, so a
-- free paper stake never offsets, fills or shows in the real book's exposure and totals.
-- The backfill moves what the paper orders already added from the real columns to the paper ones;
-- a potential payout is `stake + floor(stake × payout_rate)` on the order's copied rate (BIN-22).
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
ALTER TABLE "binary_rounds"
    ADD COLUMN "paper_up_stake" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    ADD COLUMN "paper_down_stake" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    ADD COLUMN "paper_up_potential" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    ADD COLUMN "paper_down_potential" NUMERIC(39, 0) NOT NULL DEFAULT 0;

WITH paper AS (
    SELECT
        "round_id",
        COALESCE(SUM("stake") FILTER (WHERE "side" = 'up'), 0) AS up_stake,
        COALESCE(SUM("stake") FILTER (WHERE "side" = 'down'), 0) AS down_stake,
        COALESCE(SUM("stake" + FLOOR("stake" * "payout_rate")) FILTER (WHERE "side" = 'up'), 0)
            AS up_potential,
        COALESCE(SUM("stake" + FLOOR("stake" * "payout_rate")) FILTER (WHERE "side" = 'down'), 0)
            AS down_potential
    FROM "binary_orders"
    WHERE "book" = 'paper'
    GROUP BY "round_id"
)
UPDATE "binary_rounds" r
SET "paper_up_stake" = p.up_stake,
    "paper_down_stake" = p.down_stake,
    "paper_up_potential" = p.up_potential,
    "paper_down_potential" = p.down_potential,
    "up_stake" = GREATEST(r."up_stake" - p.up_stake, 0),
    "down_stake" = GREATEST(r."down_stake" - p.down_stake, 0),
    "up_potential" = GREATEST(r."up_potential" - p.up_potential, 0),
    "down_potential" = GREATEST(r."down_potential" - p.down_potential, 0)
FROM paper p
WHERE p."round_id" = r."id";

ALTER TABLE "binary_rounds"
    ADD CONSTRAINT "binary_rounds_paper_totals" CHECK (
        "paper_up_stake" >= 0 AND "paper_down_stake" >= 0
        AND "paper_up_potential" >= 0 AND "paper_down_potential" >= 0
    );
