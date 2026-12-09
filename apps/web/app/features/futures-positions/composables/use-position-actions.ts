import { ref } from 'vue';
import { adjustFuturesMargin, placeFuturesOrder } from '~/core/api/__generated__/member/futures/futures';
import type { FuturesPosition } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';

/**
 * XUI-14: the two actions of a position row. Close sends a `MARKET` order on the other side, for
 * the whole quantity, `reduceOnly` (FUT-4, FUT-9: it never opens the opposite position); a hedge
 * side's close carries its `positionSide` instead, which makes it reduce-only (RSK-53, XUI-22).
 * Margin add / remove goes to `adjustFuturesMargin` with the position's side (RSK-10, RSK-11,
 * RSK-53). One `Idempotency-Key` per attempt,
 * kept across retries of the same action and renewed after a success (XAP-2).
 */
export function usePositionActions() {
  const submitting = ref(false);
  const failure = ref<ApiFailure | null>(null);
  let key = crypto.randomUUID();

  function reset() {
    key = crypto.randomUUID();
    failure.value = null;
  }

  async function run<T>(call: (headers: { 'Idempotency-Key': string }) => Promise<T>): Promise<T | null> {
    failure.value = null;
    submitting.value = true;
    try {
      const out = await call({ 'Idempotency-Key': key });
      key = crypto.randomUUID();
      return out;
    } catch (e) {
      failure.value = errorFailure(e);
      return null;
    } finally {
      submitting.value = false;
    }
  }

  const closeAtMarket = (p: FuturesPosition) =>
    run((headers) =>
      placeFuturesOrder(
        {
          symbol: p.symbol,
          side: p.direction === 'LONG' ? 'SELL' : 'BUY',
          type: 'MARKET',
          quantity: p.quantity,
          ...(p.positionSide === 'BOTH' ? { reduceOnly: true } : { positionSide: p.positionSide }),
        },
        { headers },
      ),
    );

  const adjustMargin = (p: FuturesPosition, type: 'ADD' | 'REMOVE', amount: string) =>
    run((headers) =>
      adjustFuturesMargin(
        p.symbol,
        {
          type,
          amount: amount.trim(),
          ...(p.positionSide === 'BOTH' ? {} : { positionSide: p.positionSide }),
        },
        { headers },
      ),
    );

  return { submitting, failure, reset, closeAtMarket, adjustMargin };
}
