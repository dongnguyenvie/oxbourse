import type { AdminCreateSpotMarketInputBody } from '~/core/api/__generated__/admin/models';
import type { AssetBody, SpotMarket } from '~/core/api/__generated__/member/models';
import {
  adminCreateSpotMarket,
  adminHaltSpotMarket,
  adminResumeSpotMarket,
} from '~/core/api/__generated__/admin/admin-spot/admin-spot';
import { listAssets } from '~/core/api/__generated__/member/assets/assets';
import { listSpotMarkets } from '~/core/api/__generated__/member/spot/spot';
import type { ActionResult, ApiFailure } from '~/core/api/api-errors';
import { adminCall } from '~/features/admin';
import { ref } from 'vue';

export type AdminMarketRow = SpotMarket;
export type AdminMarketAsset = AssetBody;
export type AdminMarketInput = AdminCreateSpotMarketInputBody;

/**
 * Spot markets (XAD-21, `exchange:markets_write`): the list with the asset registry the create
 * form picks from, create, halt and resume. Every change replaces its row with the API's answer.
 */
export function useAdminMarkets() {
  const markets = ref<AdminMarketRow[]>([]);
  const assets = ref<AdminMarketAsset[]>([]);
  const loading = ref(true);
  const failure = ref<ApiFailure | null>(null);
  /** Symbol of the row with a change in flight. */
  const pending = ref<string | null>(null);

  async function refresh() {
    const [marketResult, assetResult] = await Promise.all([
      adminCall(() => listSpotMarkets()),
      adminCall(() => listAssets()),
    ]);
    loading.value = false;
    failure.value = marketResult.failure ?? assetResult.failure;
    if (!marketResult.failure) markets.value = marketResult.data.markets ?? [];
    if (!assetResult.failure) assets.value = assetResult.data.assets ?? [];
  }

  function replace(market: AdminMarketRow) {
    markets.value = markets.value.map((row) => (row.symbol === market.symbol ? market : row));
  }

  async function change(
    symbol: string,
    run: () => Promise<ActionResult<AdminMarketRow>>,
  ): Promise<ApiFailure | null> {
    pending.value = symbol;
    const result = await run();
    pending.value = null;
    failure.value = result.failure;
    if (result.data) replace(result.data);
    return result.failure;
  }

  const halt = (symbol: string) =>
    change(symbol, () => adminCall(async () => (await adminHaltSpotMarket(symbol)).market));
  const resume = (symbol: string) =>
    change(symbol, () => adminCall(async () => (await adminResumeSpotMarket(symbol)).market));

  /** Creates a market; the dialog shows the failure itself, so the list's failure is left alone. */
  async function create(input: AdminMarketInput): Promise<ActionResult<AdminMarketRow>> {
    const result = await adminCall(async () => (await adminCreateSpotMarket(input)).market);
    if (result.data) {
      markets.value = [...markets.value, result.data].sort((a, b) => a.symbol.localeCompare(b.symbol));
    }
    return result;
  }

  return { markets, assets, loading, failure, pending, refresh, halt, resume, create };
}
