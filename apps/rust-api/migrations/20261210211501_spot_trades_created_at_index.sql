-- The 24 h statistics of the public market list (SPT-31) read the newest day of fills.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

CREATE INDEX "spot_trades_created_at_idx" ON "spot_trades" ("created_at");
