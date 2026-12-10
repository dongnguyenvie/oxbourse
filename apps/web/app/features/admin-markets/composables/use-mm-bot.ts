import {
  adminGetMmBot,
  adminStartMmBot,
  adminStopMmBot,
} from '~/core/api/__generated__/admin/admin-spot/admin-spot';
import type { MmBot } from '~/core/api/__generated__/admin/models';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall } from '~/features/admin';
import { ref } from 'vue';

/** The market-maker bot (XAD-22, `exchange:markets_write`): its status and the kill switch. */
export function useMmBot() {
  const bot = ref<MmBot | null>(null);
  const loading = ref(true);
  const busy = ref(false);
  const loadFailure = ref<ApiFailure | null>(null);
  const actionFailure = ref<ApiFailure | null>(null);

  async function refresh() {
    const result = await adminCall(() => adminGetMmBot());
    loading.value = false;
    loadFailure.value = result.failure;
    if (!result.failure) bot.value = result.data.mmBot;
  }

  /** `true` raises the kill switch, `false` removes it; resolves `true` when it went through. */
  async function setKilled(killed: boolean): Promise<boolean> {
    busy.value = true;
    const result = await adminCall(() => (killed ? adminStopMmBot() : adminStartMmBot()));
    busy.value = false;
    actionFailure.value = result.failure;
    if (result.failure) return false;
    bot.value = result.data.mmBot;
    return true;
  }

  return { bot, loading, busy, loadFailure, actionFailure, refresh, setKilled };
}
