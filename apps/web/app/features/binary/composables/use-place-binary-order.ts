import { ErrorCode, fromDisplay } from '@repo/core';
import { ref } from 'vue';
import type {
  PlaceBinaryOrderRequestBook,
  PlaceBinaryOrderRequestSide,
} from '~/core/api/__generated__/member/models';
import { placeBinaryOrder } from '~/core/api/__generated__/member/binary/binary';
import { apiFailure, errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { QUOTE_SCALE, type BinaryBook } from '../binary-types';

/** Digits with an optional fraction; the stake is never a JS number (EXC-12). */
const AMOUNT = /^\d+(\.\d+)?$/;

/** The stake text as minor units, or null when it is not a positive amount within the scale. */
export function stakeToMinor(text: string, scale = QUOTE_SCALE): bigint | null {
  const value = text.trim();
  if (!AMOUNT.test(value) || (value.split('.')[1]?.length ?? 0) > scale) return null;
  const minor = fromDisplay(value, scale);
  return minor > 0n ? minor : null;
}

/** `stake + floor(stake × rate)` in minor units, `rate` a decimal string such as `0.8500` (BIN-22). */
export function potentialPayout(stake: bigint, payoutRate: string): bigint {
  const [whole = '0', frac = ''] = payoutRate.split('.');
  const digits = frac.padEnd(4, '0').slice(0, 4);
  const rate = BigInt(whole) * 10_000n + BigInt(digits);
  return stake + (stake * rate) / 10_000n;
}

interface PlaceInput {
  symbol: string;
  roundId: string;
  side: 'UP' | 'DOWN';
  stakeText: string;
  book: BinaryBook;
  /** The binary wallet's available minor units, to refuse an overdraft before sending. */
  availableMinor: bigint;
}

/**
 * XUI-3, BIN-10, BIN-21: places an Up/Down stake. One idempotency key per (round, side, stake,
 * book) so a retry after a dropped answer returns the first order (LED-20); another tuple makes
 * a new key; a success starts a new one.
 */
export function usePlaceBinaryOrder() {
  const submitting = ref(false);
  const failure = ref<ApiFailure | null>(null);
  let signature = '';
  let key = crypto.randomUUID();

  async function place(input: PlaceInput) {
    failure.value = null;
    const stake = stakeToMinor(input.stakeText);
    if (stake === null) {
      failure.value = apiFailure(ErrorCode.INVALID_REQUEST);
      return null;
    }
    if (stake > input.availableMinor) {
      failure.value = apiFailure(ErrorCode.INSUFFICIENT_FUNDS);
      return null;
    }
    const now = `${input.roundId}|${input.side}|${stake}|${input.book}`;
    if (now !== signature) {
      signature = now;
      key = crypto.randomUUID();
    }
    submitting.value = true;
    try {
      const order = await placeBinaryOrder({
        symbol: input.symbol,
        roundId: input.roundId,
        side: input.side as PlaceBinaryOrderRequestSide,
        stake: stake.toString(),
        book: input.book as PlaceBinaryOrderRequestBook,
        idempotencyKey: key,
      });
      signature = '';
      return order;
    } catch (e) {
      failure.value = errorFailure(e);
      return null;
    } finally {
      submitting.value = false;
    }
  }

  return { submitting, failure, place };
}
