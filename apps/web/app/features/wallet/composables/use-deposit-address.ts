import { depositAddress } from '~/core/api/__generated__/member/wallet/wallet';
import type { DepositAddressOutputBody } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';

/** XUI-6, WAL-10: the member's deposit address for an asset and the networks that take it. */
export function useDepositAddress() {
  const result = ref<DepositAddressOutputBody | null>(null);
  const loading = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function load(asset: string) {
    loading.value = true;
    failure.value = null;
    result.value = null;
    try {
      result.value = await depositAddress({ asset });
    } catch (e) {
      failure.value = errorFailure(e);
    } finally {
      loading.value = false;
    }
  }

  return { result, loading, failure, load };
}
