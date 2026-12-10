import { adminAssets } from '~/core/api/__generated__/admin/admin-assets/admin-assets';
import {
  adminGetFaucetStats,
  adminGrantFaucet,
  adminSetFaucetPaused,
} from '~/core/api/__generated__/admin/admin-faucet/admin-faucet';
import { ErrorCode } from '@repo/core';
import { apiFailure, type ApiFailure } from '~/core/api/api-errors';
import { adminCall } from '~/features/admin';
import { parseUnits } from '~/features/admin-assets';
import { ref } from 'vue';
import type { AdminFaucetStats } from '../admin-faucet-types';

/**
 * FCT-20..22 (`exchange:faucet_grant`): the faucet's totals, the pause switch and a staff grant.
 * The amount is typed as a decimal and turned into integer minor units at the asset's scale
 * without `Number` (EXC-12). One `Idempotency-Key` per grant form, kept across retries and
 * renewed once a grant went through. `scales` stays null until the asset registry was read: an
 * amount is never shown at a guessed scale, and each load keeps its own failure (XAD-35).
 */
export function useAdminFaucet() {
  const stats = ref<AdminFaucetStats | null>(null);
  const scales = ref<Record<string, number> | null>(null);
  const loading = ref(true);
  const busy = ref(false);
  const statsFailure = ref<ApiFailure | null>(null);
  const assetsFailure = ref<ApiFailure | null>(null);
  let key = crypto.randomUUID();

  async function refresh() {
    const [s, a] = await Promise.all([
      adminCall(() => adminGetFaucetStats()),
      adminCall(() => adminAssets()),
    ]);
    loading.value = false;
    statsFailure.value = s.failure;
    assetsFailure.value = a.failure;
    if (!s.failure) stats.value = s.data.stats;
    if (!a.failure) scales.value = Object.fromEntries(a.data.assets.map((x) => [x.code, x.scale]));
  }

  async function setPaused(paused: boolean): Promise<ApiFailure | null> {
    busy.value = true;
    const result = await adminCall(() => adminSetFaucetPaused({ paused }));
    busy.value = false;
    if (result.failure) return result.failure;
    stats.value = result.data.stats;
    return null;
  }

  /** `amount` is the decimal text typed by staff. */
  async function grant(memberId: string, asset: string, amount: string): Promise<ApiFailure | null> {
    const scale = scales.value?.[asset];
    const minor = scale === undefined ? null : parseUnits(amount, scale);
    if (!memberId.trim() || minor === null || BigInt(minor) <= 0n)
      return apiFailure(ErrorCode.INVALID_REQUEST);
    busy.value = true;
    const result = await adminCall(() =>
      adminGrantFaucet(
        { memberId: memberId.trim(), asset, amount: minor },
        { headers: { 'Idempotency-Key': key } },
      ),
    );
    busy.value = false;
    if (result.failure) return result.failure;
    key = crypto.randomUUID();
    await refresh();
    return null;
  }

  /** A new key for the next grant (the form changed). */
  function resetKey() {
    key = crypto.randomUUID();
  }

  return { stats, scales, loading, busy, statsFailure, assetsFailure, refresh, setPaused, grant, resetKey };
}
