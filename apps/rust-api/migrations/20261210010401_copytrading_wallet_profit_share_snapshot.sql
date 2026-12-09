-- The profit-share rate a copy wallet was opened under (CPY-33), OXB-9.4: set when the copier
-- follows, so a later change of the portfolio's profitShareBps never reaches a running copy wallet.
-- Never edit this file once it is applied (ENG-400).
ALTER TABLE "copy_wallets" ADD COLUMN "profit_share_bps" INTEGER;
UPDATE "copy_wallets" w SET "profit_share_bps" = p."profit_share_bps"
    FROM "copy_lead_portfolios" p WHERE p."id" = w."portfolio_id";
UPDATE "copy_wallets" SET "profit_share_bps" = 0 WHERE "profit_share_bps" IS NULL;
ALTER TABLE "copy_wallets" ALTER COLUMN "profit_share_bps" SET NOT NULL;
ALTER TABLE "copy_wallets" ADD CONSTRAINT "copy_wallets_profit_share" CHECK ("profit_share_bps" BETWEEN 0 AND 2000);
