-- The plan of a copy (copy-trading.md CPY-27, CPY-28), OXB-9.23.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

-- copy_mirrors.plan: the orders a copy places (its side, reduce-only and opening quantities and
-- IOC limits, leverage, margin, TP/SL, the leverage to set and a skipped opening part), written
-- in the transaction that sizes the copy and moves its margin. A copy worked again (its batch was
-- cancelled or the process stopped after the order and before its outcome was recorded) places
-- this plan, never one sized again from the wallet's new position, so the futures order keys
-- `copy:<leadFillKey>:<r|o>` meet the same payload (XAP-2). NULL until the copy is sized.
ALTER TABLE "copy_mirrors" ADD COLUMN "plan" JSONB;
