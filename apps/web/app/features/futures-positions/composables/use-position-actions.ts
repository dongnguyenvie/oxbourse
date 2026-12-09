import { ref } from 'vue';
import { adjustFuturesMargin, placeFuturesOrder } from '~/core/api/__generated__/member/futures/futures';
import type { FuturesPosition } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';

/**
 * XUI-14: the two actions of a position row. Close sends a `MARKET` order on the other side, for
 * the whole quantity, `reduceOnly` (FUT-4, FUT-9: it never opens the opposite position). Margin
 * add / remove goes to `adjustFuturesMargin` (RSK-10, RSK-11). One `Idempotency-Key` per attempt,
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
          reduceOnly: true,
        },
        { headers },
      ),
    );

  const adjustMargin = (symbol: string, type: 'ADD' | 'REMOVE', amount: string) =>
    run((headers) => adjustFuturesMargin(symbol, { type, amount: amount.trim() }, { headers }));

  return { submitting, failure, reset, closeAtMarket, adjustMargin };
}
