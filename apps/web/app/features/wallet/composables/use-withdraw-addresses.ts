import {
  addWithdrawAddress,
  removeWithdrawAddress,
  setWithdrawWhitelist,
  listWithdrawAddresses,
} from '~/core/api/__generated__/member/wallet/wallet';
import type { AddWithdrawAddressRequest, WithdrawAddress } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';

/**
 * XUI-24, WAL-29: the member's withdraw whitelist. `refresh()` reads the switch and the
 * addresses; each change needs a fresh step-up (SEC-9), returns the failure instead of throwing
 * (ENG-300) and reloads the list when it worked.
 */
export function useWithdrawAddresses() {
  const enabled = ref(false);
  const addresses = ref<WithdrawAddress[]>([]);
  const loading = ref(false);
  const loaded = ref(false);
  const saving = ref(false);
  const loadFailure = ref<ApiFailure | null>(null);

  async function refresh() {
    loading.value = true;
    loadFailure.value = null;
    try {
      const out = await listWithdrawAddresses();
      enabled.value = out.whitelistEnabled;
      addresses.value = out.addresses;
      loaded.value = true;
    } catch (e) {
      loadFailure.value = errorFailure(e);
    } finally {
      loading.value = false;
    }
  }

  async function change(call: () => Promise<unknown>): Promise<ApiFailure | null> {
    saving.value = true;
    try {
      await call();
    } catch (e) {
      return errorFailure(e);
    } finally {
      saving.value = false;
    }
    await refresh();
    return null;
  }

  const setEnabled = (value: boolean) => change(() => setWithdrawWhitelist({ enabled: value }));
  const add = (input: AddWithdrawAddressRequest) => change(() => addWithdrawAddress(input));
  const remove = (id: string) => change(() => removeWithdrawAddress(id));

  return { enabled, addresses, loading, loaded, saving, loadFailure, refresh, setEnabled, add, remove };
}
