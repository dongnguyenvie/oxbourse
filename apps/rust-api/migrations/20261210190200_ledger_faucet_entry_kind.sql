-- Ledger: the `faucet` entry kind (FCT, master's faucet plan added it to the old enum type) is
-- kept by the TEXT + CHECK form of the entry kinds (OXB-14.18 replaced the enum with a CHECK).
ALTER TABLE "ledger_entries" DROP CONSTRAINT "ledger_entries_kind_values";
ALTER TABLE "ledger_entries" ADD CONSTRAINT "ledger_entries_kind_values" CHECK ("kind" IN ('deposit', 'withdrawal', 'transfer', 'trade', 'fee', 'binary_stake', 'binary_payout', 'funding', 'liquidation', 'insurance', 'adjustment', 'faucet'));
