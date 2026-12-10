import { ErrorCode, formatMinor, fromDisplay } from '@repo/core';
import { createWithdrawal, listMyWithdrawals } from '~/core/api/__generated__/member/wallet/wallet';
import type { Withdrawal } from '~/core/api/__generated__/member/models';
import { apiFailure, errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';
import { isWalletAddress } from '../wallet-rules';
import type { WalletAsset } from '../wallet-types';

const AMOUNT = /^\d+(\.\d+)?$/;
const PAGE_SIZE = 20;

export interface WithdrawInput {
  asset: WalletAsset;
  chainId: number;
  /** A decimal string such as "1.5" (XUI-7). */
  amount: string;
  address: string;
}

/**
 * XUI-6, WAL-20: request a withdrawal and read the member's history. The amount is parsed from
 * decimal text at the asset's scale into integer minor units, never through `Number`
 * (EXC-12); an invalid address or amount never reaches the API. One idempotency key per form,
 * kept across retries so a repeat returns the first withdrawal (WAL-25); `reset()` makes a new one.
 */
export function useWithdrawals() {
  const items = ref<Withdrawal[]>([]);
  const hasMore = ref(false);
  const loading = ref(false);
  const loaded = ref(false);
  const submitting = ref(false);
  const failure = ref<ApiFailure | null>(null);
  /** XUI-25: a failed read of the history, apart from a refused request of the form. */
  const loadFailure = ref<ApiFailure | null>(null);
  let cursor: string | undefined;
  let key = crypto.randomUUID();

  function reset() {
    key = crypto.randomUUID();
    failure.value = null;
  }

  async function page(after?: string) {
    loading.value = true;
    loadFailure.value = null;
    try {
      const out = await listMyWithdrawals({ first: PAGE_SIZE, after });
      items.value = after ? [...items.value, ...out.data] : out.data;
      hasMore.value = out.pageInfo.hasNextPage;
      cursor = out.pageInfo.endCursor ?? undefined;
      loaded.value = true;
    } catch (e) {
      loadFailure.value = errorFailure(e);
    } finally {
      loading.value = false;
    }
  }

  const refresh = () => page();
  const loadMore = () => (hasMore.value && cursor ? page(cursor) : Promise.resolve());

  async function submit(input: WithdrawInput, availableMinor: bigint): Promise<boolean> {
    failure.value = null;
    const text = input.amount.trim();
    const decimals = text.split('.')[1]?.length ?? 0;
    if (!isWalletAddress(input.address)) {
      failure.value = apiFailure(ErrorCode.INVALID_ADDRESS);
      return false;
    }
    if (!AMOUNT.test(text) || decimals > input.asset.scale) {
      failure.value = apiFailure(ErrorCode.INVALID_REQUEST);
      return false;
    }
    const minor = fromDisplay(text, input.asset.scale);
    if (minor <= 0n) {
      failure.value = apiFailure(ErrorCode.INVALID_REQUEST);
      return false;
    }
    if (minor > availableMinor) {
      failure.value = apiFailure(ErrorCode.INSUFFICIENT_FUNDS);
      return false;
    }
    submitting.value = true;
    try {
      await createWithdrawal({
        asset: input.asset.code,
        chainId: input.chainId,
        amount: formatMinor(minor),
        address: input.address.trim(),
        idempotencyKey: key,
      });
      key = crypto.randomUUID();
      return true;
    } catch (e) {
      failure.value = errorFailure(e);
      return false;
    } finally {
      submitting.value = false;
    }
  }

  return {
    items,
    hasMore,
    loading,
    loaded,
    submitting,
    failure,
    loadFailure,
    reset,
    refresh,
    loadMore,
    submit,
  };
}
