-- Copy wallet funds accounts are the ledger system accounts `copy:<walletId>` (CPY-16). The
-- name check allowed only `^[a-z_]+(:[A-Z0-9]{2,12})?$`, which a UUID suffix violates: widen it.
ALTER TABLE "ledger_accounts" DROP CONSTRAINT "ledger_accounts_system_name";
ALTER TABLE "ledger_accounts" ADD CONSTRAINT "ledger_accounts_system_name" CHECK (
    "system_name" IS NULL
    OR "system_name" ~ '^[a-z_]+(:[A-Z0-9]{2,12})?$'
    OR "system_name" ~ '^copy:[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'
);
