-- Seed of the asset registry (WAL-6): ETH (scale 18, native on Sepolia), USDT and USDC (scale 6),
-- BTC (scale 8, no network: trading-only in paper mode and for the index), OXB-3.2.
-- The USDT and USDC networks are ERC-20 test tokens whose address is config (WAL-1, WAL-6): a
-- migration cannot read config, so staff or the dev seed add them with the address (WAL-4).
-- Idempotent; never edit this file once it is applied (ENG-400).

INSERT INTO "assets" ("id", "code", "name", "scale", "enabled", "updated_at") VALUES
    ('0192a000-0000-7000-8000-000000000001', 'ETH', 'Ether', 18, true, now()),
    ('0192a000-0000-7000-8000-000000000002', 'USDT', 'Tether USD', 6, true, now()),
    ('0192a000-0000-7000-8000-000000000003', 'USDC', 'USD Coin', 6, true, now()),
    ('0192a000-0000-7000-8000-000000000004', 'BTC', 'Bitcoin', 8, true, now())
ON CONFLICT ("code") DO NOTHING;

-- ETH is native on Sepolia (chain id 11155111); 12 confirmations (WAL-11), deposits and
-- withdrawals on, minimum deposit 0.001 ETH, withdrawal 0.01 ETH minimum, 0.0005 ETH fee.
INSERT INTO "asset_networks" (
    "id", "asset_id", "chain_id", "kind", "contract_address", "decimals", "min_deposit",
    "min_withdraw", "max_withdraw", "withdraw_fee", "confirmations", "deposit_enabled",
    "withdraw_enabled", "updated_at"
)
SELECT '0192a000-0000-7000-8000-000000000101', "id", 11155111, 'native', NULL, 18,
       1000000000000000, 10000000000000000, NULL, 500000000000000, 12, true, true, now()
FROM "assets" WHERE "code" = 'ETH'
ON CONFLICT ("asset_id", "chain_id") DO NOTHING;
