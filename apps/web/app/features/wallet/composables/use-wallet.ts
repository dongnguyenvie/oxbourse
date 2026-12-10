import { listAssets } from '~/core/api/__generated__/member/assets/assets';
import { listBalances } from '~/core/api/__generated__/member/ledger/ledger';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { computed, ref } from 'vue';
import { formatAssetAmount } from '~/shared/utils/format-amount';
import { createLatest } from '../wallet-rules';
import { WALLET_TYPES, type WalletAsset, type WalletBalanceRow, type WalletType } from '../wallet-types';

const PAGE_SIZE = 100;

function isWalletType(value: string): value is WalletType {
  return (WALLET_TYPES as readonly string[]).includes(value);
}

/**
 * XUI-6 / XUI-7: the member's balances per wallet type. Amounts arrive as minor-unit digit
 * strings and are formatted at the asset's display decimals through `bigint`, never `Number`
 * (EXC-12, XUI-30).
 * `refresh()` reloads the asset registry and every balance page (real book).
 */
export function useWallet() {
  const assets = ref<WalletAsset[]>([]);
  const rows = ref<WalletBalanceRow[]>([]);
  const loading = ref(false);
  const loaded = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const latest = createLatest();

  async function refresh() {
    const isLatest = latest.start();
    loading.value = true;
    failure.value = null;
    try {
      const registry = (await listAssets()).assets.filter((a) => a.enabled);
      const byId = new Map(registry.map((a) => [a.id, a]));
      const next: WalletBalanceRow[] = [];
      let after: string | undefined;
      for (;;) {
        const page = await listBalances({ first: PAGE_SIZE, after, book: 'real' });
        for (const b of page.data ?? []) {
          const asset = byId.get(b.assetId);
          if (!asset || !isWalletType(b.walletType)) continue;
          const available = BigInt(b.available);
          const locked = BigInt(b.locked);
          next.push({
            assetId: asset.id,
            code: asset.code,
            scale: asset.scale,
            walletType: b.walletType,
            availableMinor: available.toString(),
            lockedMinor: locked.toString(),
            available: formatAssetAmount(available, asset.scale, asset.code),
            locked: formatAssetAmount(locked, asset.scale, asset.code),
            empty: available === 0n,
          });
        }
        if (!page.pageInfo.hasNextPage || !page.pageInfo.endCursor) break;
        after = page.pageInfo.endCursor;
      }
      if (!isLatest()) return;
      assets.value = registry.map((a) => ({
        id: a.id,
        code: a.code,
        name: a.name,
        scale: a.scale,
        depositChains: a.networks.filter((n) => n.depositEnabled).map((n) => n.chainId),
        withdrawChains: a.networks.filter((n) => n.withdrawEnabled).map((n) => n.chainId),
      }));
      rows.value = next;
      loaded.value = true;
    } catch (e) {
      if (isLatest()) failure.value = errorFailure(e);
    } finally {
      if (isLatest()) loading.value = false;
    }
  }

  const byWallet = computed(() =>
    WALLET_TYPES.map((walletType) => ({
      walletType,
      rows: rows.value.filter((r) => r.walletType === walletType),
    })),
  );

  /** The available minor units of one asset in one wallet; zero when no line exists. */
  function availableMinor(assetId: string, walletType: WalletType): bigint {
    const row = rows.value.find((r) => r.assetId === assetId && r.walletType === walletType);
    return row ? BigInt(row.availableMinor) : 0n;
  }

  return { assets, rows, byWallet, loading, loaded, failure, refresh, availableMinor };
}

export type WalletState = ReturnType<typeof useWallet>;
