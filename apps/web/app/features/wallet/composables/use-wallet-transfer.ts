import { ErrorCode, formatMinor, fromDisplay } from '@repo/core';
import type {
  CreateTransferRequestFrom,
  CreateTransferRequestTo,
} from '~/core/api/__generated__/member/models';
import { createTransfer } from '~/core/api/__generated__/member/ledger/ledger';
import { apiFailure, errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';
import type { WalletAsset, WalletType } from '../wallet-types';

/** Digits with an optional fraction: what `fromDisplay` accepts for a positive amount. */
const AMOUNT = /^\d+(\.\d+)?$/;

export interface TransferInput {
  asset: WalletAsset;
  from: WalletType;
  to: WalletType;
  /** What the member typed: a decimal string such as "1.5". */
  amount: string;
  /** The member's available minor units in `from`, to refuse an overdraft before sending. */
  availableMinor: bigint;
}

/**
 * XUI-6: move funds between the member's own wallets. The amount is parsed from the decimal
 * text at the asset's scale into minor units without `Number` (XUI-7, EXC-12); more decimals
 * than the scale, zero, or more than the available balance never reach the API. One
 * `Idempotency-Key` per attempt, kept across retries of the same form so a repeat returns the
 * first result (LED-20); `reset()` makes a new one.
 */
export function useWalletTransfer() {
  const submitting = ref(false);
  const failure = ref<ApiFailure | null>(null);
  let key = crypto.randomUUID();

  function reset() {
    key = crypto.randomUUID();
    failure.value = null;
  }

  async function submit(input: TransferInput): Promise<boolean> {
    failure.value = null;
    const text = input.amount.trim();
    const decimals = text.split('.')[1]?.length ?? 0;
    if (!AMOUNT.test(text) || decimals > input.asset.scale) {
      failure.value = apiFailure(ErrorCode.INVALID_REQUEST);
      return false;
    }
    const minor = fromDisplay(text, input.asset.scale);
    if (minor <= 0n) {
      failure.value = apiFailure(ErrorCode.INVALID_REQUEST);
      return false;
    }
    if (minor > input.availableMinor) {
      failure.value = apiFailure(ErrorCode.INSUFFICIENT_FUNDS);
      return false;
    }
    submitting.value = true;
    try {
      await createTransfer(
        {
          assetId: input.asset.id,
          amount: formatMinor(minor),
          from: input.from as CreateTransferRequestFrom,
          to: input.to as CreateTransferRequestTo,
        },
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

  return { submitting, failure, submit, reset };
}
