import { ErrorCode, formatMinor, fromDisplay } from '@repo/core';
import { createFaucetTopup } from '~/core/api/__generated__/member/faucet/faucet';
import { apiFailure, errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';
import { isOverPerRequest } from '../faucet-rules';

const AMOUNT = /^\d+(\.\d+)?$/;

export interface TopupInput {
  /** The asset code such as `USDT`. */
  asset: string;
  scale: number;
  /** The asset's per-request cap in minor units (FCT-5). */
  perRequestMax: string;
  /** A decimal string such as "100.5" (XUI-7). */
  amount: string;
}

/**
 * FCT-10: request a demo top-up. The amount is parsed from decimal text at the asset's scale into
 * minor units without `Number` (EXC-12); zero, too many decimals or more than the per-request
 * cap (XUI-25) never reach the API. One
 * `Idempotency-Key` per form, kept across retries so a repeat returns the first grant;
 * `reset()` makes a new one.
 */
export function useFaucetTopup() {
  const submitting = ref(false);
  const failure = ref<ApiFailure | null>(null);
  let key = crypto.randomUUID();

  function reset() {
    key = crypto.randomUUID();
    failure.value = null;
  }

  async function submit(input: TopupInput): Promise<boolean> {
    failure.value = null;
    const text = input.amount.trim();
    const decimals = text.split('.')[1]?.length ?? 0;
    if (!AMOUNT.test(text) || decimals > input.scale) {
      failure.value = apiFailure(ErrorCode.INVALID_REQUEST);
      return false;
    }
    const minor = fromDisplay(text, input.scale);
    if (minor <= 0n) {
      failure.value = apiFailure(ErrorCode.INVALID_REQUEST);
      return false;
    }
    if (isOverPerRequest(minor, input.perRequestMax)) {
      failure.value = apiFailure(ErrorCode.FAUCET_LIMIT_EXCEEDED, {
        limit: input.perRequestMax,
        remaining: input.perRequestMax,
      });
      return false;
    }
    submitting.value = true;
    try {
      await createFaucetTopup(
        { asset: input.asset, amount: formatMinor(minor) },
        { headers: { 'Idempotency-Key': key } },
      );
      key = crypto.randomUUID();
      return true;
    } catch (e) {
      failure.value = errorFailure(e);
      return false;
    } finally {
      submitting.value = false;
    }
  }

  return { submitting, failure, reset, submit };
}
