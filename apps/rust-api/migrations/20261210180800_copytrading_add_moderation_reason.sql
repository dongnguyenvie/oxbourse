-- The reason of the last staff moderation of a lead portfolio (suspend, restore, hide, cap), shown
-- to the lead trader (copy-trading.md CPY-50), OXB-9.8. Never edit this file once it is applied
-- (ENG-400).
ALTER TABLE "copy_lead_portfolios" ADD COLUMN "moderation_reason" TEXT;
