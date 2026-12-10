-- wallet_withdrawals keeps the asset code and ledger scale it was requested in (WAL-25), so the
-- wallet reads its withdrawals without joining the assets module's `assets` table (ENG-129,
-- ENG-567). The code and scale of an asset never change (WAL-3), so the copy is exact; the
-- backfill reads `assets` once, here, as a schema migration.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
ALTER TABLE "wallet_withdrawals"
    ADD COLUMN "asset_code" TEXT,
    ADD COLUMN "asset_scale" SMALLINT;

UPDATE "wallet_withdrawals" w
SET "asset_code" = a."code", "asset_scale" = a."scale"
FROM "assets" a
WHERE a."id" = w."asset_id";

ALTER TABLE "wallet_withdrawals"
    ALTER COLUMN "asset_code" SET NOT NULL,
    ALTER COLUMN "asset_scale" SET NOT NULL;
