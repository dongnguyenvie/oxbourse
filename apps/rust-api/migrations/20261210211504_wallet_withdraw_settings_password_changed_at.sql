-- The member's last password set, change or removal (auth.passwordChanged, ACC-204): withdrawals
-- are flagged SECURITY_CHANGE for 24 h after it, as after a whitelist change (WAL-26).
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

ALTER TABLE "wallet_withdraw_settings" ADD COLUMN "password_changed_at" TIMESTAMPTZ(6);
