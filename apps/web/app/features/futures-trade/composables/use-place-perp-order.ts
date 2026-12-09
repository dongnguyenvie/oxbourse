import { ref } from 'vue';
import { placeFuturesOrder, setFuturesLeverage } from '~/core/api/__generated__/member/futures/futures';
import type {
  FuturesOrder,
  PlaceFuturesOrderInputBodyPositionSide,
  PlaceFuturesOrderInputBodyTimeInForce,
  PlaceFuturesOrderInputBodyWorkingType,
} from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { draftIssue, hasLimitPrice, isStop, positionSideOf } from '../order-validation';
import type { PerpDraft, PerpIssue, PerpMarket, SettleFunds } from '../futures-trade-types';

/**
 * XUI-5 / XUI-16 / XUI-22: places a perp order (FUT-3, FUT-4, FUT-18): limit, market, stop-market or
 * stop-limit, with an optional attached take-profit and stop-loss; in hedge mode with the
 * `positionSide` it opens or closes and no `reduceOnly` (RSK-53). The form's checks run first (`draftIssue`); a refused
 * draft never reaches the API. When the typed leverage differs from the member's current one on the
 * symbol it is set first (`setFuturesLeverage`, RSK-10). One `Idempotency-Key` per attempt, kept
 * across retries so a repeat returns the first result (XAP-2); `reset()` makes a new one.
 */
export function usePlacePerpOrder() {
  const submitting = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const issue = ref<PerpIssue | null>(null);
  let key = crypto.randomUUID();
  let leverageKey = crypto.randomUUID();

  function reset() {
    key = crypto.randomUUID();
    leverageKey = crypto.randomUUID();
    failure.value = null;
    issue.value = null;
  }

  /**
   * `currentLeverage` is the open position's leverage, `null` when there is none; `hedge` is the
   * member's position mode (RSK-53).
   */
  async function submit(
    symbol: string,
    draft: PerpDraft,
    market: PerpMarket,
    funds: SettleFunds | null,
    currentLeverage: number | null,
    hedge = false,
  ): Promise<FuturesOrder | null> {
    failure.value = null;
    issue.value = draftIssue(draft, market, funds, hedge);
    if (issue.value) return null;
    const limit = hasLimitPrice(draft);
    const stop = isStop(draft);
    const tp = draft.takeProfit.trim();
    const sl = draft.stopLoss.trim();
    submitting.value = true;
    try {
      if (draft.leverage !== currentLeverage) {
        await setFuturesLeverage(
          { symbol, leverage: draft.leverage },
          { headers: { 'Idempotency-Key': leverageKey } },
        );
        leverageKey = crypto.randomUUID();
      }
      const order = await placeFuturesOrder(
        {
          symbol,
          side: draft.side,
          type: draft.kind,
          quantity: draft.quantity.trim(),
          ...(hedge
            ? { positionSide: positionSideOf(draft, true) as PlaceFuturesOrderInputBodyPositionSide }
            : { reduceOnly: draft.reduceOnly }),
          ...(limit
            ? {
                timeInForce: draft.tif as PlaceFuturesOrderInputBodyTimeInForce,
                price: draft.price.trim(),
              }
            : {}),
          ...(stop
            ? {
                stopPrice: draft.stopPrice.trim(),
                workingType: draft.workingType as PlaceFuturesOrderInputBodyWorkingType,
              }
            : {}),
          ...(tp !== '' ? { takeProfitPrice: tp } : {}),
          ...(sl !== '' ? { stopLossPrice: sl } : {}),
        },
        { headers: { 'Idempotency-Key': key } },
      );
      key = crypto.randomUUID();
      return order;
    } catch (e) {
      failure.value = errorFailure(e);
      return null;
    } finally {
      submitting.value = false;
    }
  }

  return { submitting, failure, issue, submit, reset };
}
