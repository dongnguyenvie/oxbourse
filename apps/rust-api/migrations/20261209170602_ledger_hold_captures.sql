-- Partial capture of a hold (LED-13), OXB-7.4: `captured` is what entries have taken from the hold
-- so far; the hold keeps `amount − captured` locked until it closes. A hold is found by its
-- reference while it is open (the ledger-writer of an engine, LED-22).
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
ALTER TABLE "ledger_holds"
    ADD COLUMN "captured" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    ADD CONSTRAINT "ledger_holds_captured_range" CHECK ("captured" >= 0 AND "captured" <= "amount");

CREATE INDEX "ledger_holds_open_reference_idx" ON "ledger_holds" ("reference") WHERE "status" = 'open';
