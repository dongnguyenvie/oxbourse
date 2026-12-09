import {
  adminAssets,
  adminCreateAsset,
  adminCreateAssetNetwork,
  adminUpdateAsset,
  adminUpdateAssetNetwork,
} from '~/core/api/__generated__/admin/admin-assets/admin-assets';
import type {
  AdminCreateAssetInputBody,
  AdminCreateAssetNetworkInputBody,
  AdminUpdateAssetInputBody,
  AdminUpdateAssetNetworkInputBody,
  AssetBody,
} from '~/core/api/__generated__/admin/models';
import { adminCall } from '~/features/admin';
import type { ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';

export type AdminAsset = AssetBody;

/** The asset registry for staff (XAD-12, WAL-8, `exchange:assets_write`): every asset with its networks, and the four writes. */
export function useAdminAssets() {
  const assets = ref<AdminAsset[]>([]);
  const loading = ref(true);
  const saving = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function refresh() {
    const result = await adminCall(() => adminAssets());
    loading.value = false;
    failure.value = result.failure;
    if (!result.failure) assets.value = result.data.assets;
  }

  /** Runs a write and merges the asset it answers into the list; returns the failure, if any. */
  async function write(run: () => Promise<{ asset: AdminAsset }>): Promise<ApiFailure | null> {
    saving.value = true;
    const result = await adminCall(run);
    saving.value = false;
    failure.value = result.failure;
    if (result.failure) return result.failure;
    const next = result.data.asset;
    const at = assets.value.findIndex((a) => a.id === next.id);
    if (at >= 0) assets.value.splice(at, 1, next);
    else assets.value = [...assets.value, next].sort((a, b) => a.code.localeCompare(b.code));
    return null;
  }

  return {
    assets,
    loading,
    saving,
    failure,
    refresh,
    createAsset: (body: AdminCreateAssetInputBody) => write(() => adminCreateAsset(body)),
    updateAsset: (assetId: string, body: AdminUpdateAssetInputBody) =>
      write(() => adminUpdateAsset(assetId, body)),
    createNetwork: (assetId: string, body: AdminCreateAssetNetworkInputBody) =>
      write(() => adminCreateAssetNetwork(assetId, body)),
    updateNetwork: (assetId: string, networkId: string, body: AdminUpdateAssetNetworkInputBody) =>
      write(() => adminUpdateAssetNetwork(assetId, networkId, body)),
  };
}
