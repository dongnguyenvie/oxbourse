import type { FaucetAssetStats, FaucetStats } from '~/core/api/__generated__/admin/models';

/** The faucet's staff view (FCT-21): flags, who paused, and the per-asset totals. */
export type AdminFaucetStats = FaucetStats;
export type AdminFaucetAssetRow = FaucetAssetStats;
