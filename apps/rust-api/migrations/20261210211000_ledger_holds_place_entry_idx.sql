-- WAL-26: the wallet's untraded-deposit check skips the `trade` entries that placed a hold.
CREATE INDEX "ledger_holds_place_entry_idx" ON "ledger_holds" ("place_entry_id");
