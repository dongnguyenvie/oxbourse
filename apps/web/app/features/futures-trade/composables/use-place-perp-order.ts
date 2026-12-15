import { ref } from 'vue';
import { ErrorCode } from '@repo/core';
import { placeFuturesOrder, setFuturesLeverage } from '~/core/api/__generated__/member/futures/futures';
import type {
  FuturesOrder,
  PlaceFuturesOrderRequest,
  PlaceFuturesOrderRequestPositionSide,
  PlaceFuturesOrderRequestTimeInForce,
  PlaceFuturesOrderRequestWorkingType,
} from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { createAttemptKey } from '../futures-rules';
import { draftIssue, hasLimitPrice, isStop, positionSideOf } from '../order-validation';
import type { PerpDraft, PerpIssue, PerpMarket } from '../futures-trade-types';

/**
 * XUI-5 / XUI-16 / XUI-22: places a perp order (FUT-3, FUT-4, FUT-18): limit, market, stop-market or
 * stop-limit, with an optional attached take-profit and stop-loss; in hedge mode with the
 * `positionSide` it opens or closes and no `reduceOnly` (RSK-53). The form's syntax checks run first (`draftIssue`) and its quote must allow the order
 * (the form gates the call, XUI-34); a refused draft never reaches the API. When the typed leverage differs from the member's current one on the
 * symbol it is set first (`setFuturesLeverage`, RSK-10). One `Idempotency-Key` per body for each
 * of the two calls, kept across retries of that body so a repeat returns the first result (XAP-2);
 * an edited body, a success, an `IDEMPOTENCY_CONFLICT` or `reset()` makes a new one (XUI-23).
 */
export function usePlacePerpOrder() {
  const submitting = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const issue = ref<PerpIssue | null>(null);
  /**
   * XUI-34: the leverage the submit changed before its placement failed or was left unanswered:
   * the leverage change is not undone (FUT-28), so the form says so and the account reloads.
   */
  const leverageChanged = ref<number | null>(null);
  const orderKey = createAttemptKey();
  const leverageKey = createAttemptKey();

  function renewKeys() {
    orderKey.renew();
    leverageKey.renew();
  }

  function reset() {
    renewKeys();
    failure.value = null;
    leverageChanged.value = null;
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
    currentLeverage: number | null,
    hedge = false,
  ): Promise<FuturesOrder | null> {
    failure.value = null;
    leverageChanged.value = null;
    issue.value = draftIssue(draft, market);
    if (issue.value) return null;
    const limit = hasLimitPrice(draft);
    const stop = isStop(draft);
    const tp = draft.takeProfit.trim();
    const sl = draft.stopLoss.trim();
    submitting.value = true;
    try {
      if (draft.leverage !== currentLeverage) {
        const leverage = { symbol, leverage: draft.leverage };
        await setFuturesLeverage(leverage, {
          headers: { 'Idempotency-Key': leverageKey.keyFor(leverage) },
        });
        leverageKey.renew();
        leverageChanged.value = draft.leverage;
      }
      const body: PlaceFuturesOrderRequest = {
        symbol,
        side: draft.side,
        type: draft.kind,
        quantity: draft.quantity.trim(),
        ...(hedge
          ? { positionSide: positionSideOf(draft, true) as PlaceFuturesOrderRequestPositionSide }
          : { reduceOnly: draft.reduceOnly }),
        ...(limit
          ? {
              timeInForce: draft.tif as PlaceFuturesOrderRequestTimeInForce,
              price: draft.price.trim(),
            }
          : {}),
        ...(stop
          ? {
              stopPrice: draft.stopPrice.trim(),
              workingType: draft.workingType as PlaceFuturesOrderRequestWorkingType,
            }
          : {}),
        ...(tp !== '' ? { takeProfitPrice: tp } : {}),
        ...(sl !== '' ? { stopLossPrice: sl } : {}),
      };
      const { order } = await placeFuturesOrder(body, {
        headers: { 'Idempotency-Key': orderKey.keyFor(body) },
      });
      orderKey.renew();
      leverageChanged.value = null;
      return order;
    } catch (e) {
      failure.value = errorFailure(e);
      if (failure.value.code === ErrorCode.IDEMPOTENCY_CONFLICT) renewKeys();
      return null;
    } finally {
      submitting.value = false;
    }
  }

  return { submitting, failure, issue, leverageChanged, submit, reset };
}
