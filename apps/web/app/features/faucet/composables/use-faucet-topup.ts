import { ErrorCode, formatMinor, fromDisplay } from '@repo/core';
import { createFaucetTopup, getFaucetAllowance } from '~/core/api/__generated__/member/faucet/faucet';
import { apiFailure, errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';
import { overLimit } from '../faucet-rules';

const AMOUNT = /^\d+(\.\d+)?$/;

export interface TopupInput {
  /** The asset code such as `USDT`. */
  asset: string;
  scale: number;
  /** The asset's per-request cap in minor units (FCT-5). */
  perRequestMax: string;
  /** The asset's daily cap in minor units (FCT-5). */
  dailyMax: string;
  /** What is left of it today (FCT-6), null while unknown. */
  leftToday: string | null;
  /** A decimal string such as "100.5" (XUI-7). */
  amount: string;
}

/**
 * FCT-10: request a demo top-up. The amount is parsed from decimal text at the asset's scale into
 * minor units without `Number` (EXC-12); zero, too many decimals, more than the per-request
 * cap (XUI-25) or than what is left today (FCT-25) never reach the API. One
 * `Idempotency-Key` per form, kept across retries so a repeat returns the first grant;
 * `reset()` makes a new one.
 */
export function useFaucetTopup() {
  const submitting = ref(false);
  const failure = ref<ApiFailure | null>(null);
  /** Asset code → minor units left today (FCT-6); empty until read, or when the read failed. */
  const leftToday = ref<Record<string, string>>({});
  let key = crypto.randomUUID();

  async function loadAllowance() {
    try {
      const out = await getFaucetAllowance();
      leftToday.value = Object.fromEntries(out.assets.map((a) => [a.asset, a.leftToday]));
    } catch {
      // No figure to show: the row and Max stay off, and the API still judges the daily total.
      leftToday.value = {};
    }
  }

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
    const over = overLimit(minor, input, input.leftToday);
    if (over) {
      failure.value = apiFailure(ErrorCode.FAUCET_LIMIT_EXCEEDED, over);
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
      // Another tab or device may have used some of today's allowance.
      void loadAllowance();
      return false;
    } finally {
      submitting.value = false;
    }
  }

  return { submitting, failure, leftToday, loadAllowance, reset, submit };
}
