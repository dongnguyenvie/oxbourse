-- The 24 h statistics of the public market list (FUT-24) read the newest day of fills.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

CREATE INDEX "futures_trades_created_at_idx" ON "futures_trades" ("created_at");
