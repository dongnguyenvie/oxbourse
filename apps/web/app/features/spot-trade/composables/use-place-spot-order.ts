import { ref } from 'vue';
import { placeSpotOrder } from '~/core/api/__generated__/member/spot/spot';
import type { PlaceSpotOrderInputBodyTimeInForce, SpotOrder } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { draftIssue } from '../order-validation';
import type { AssetFunds, DraftIssue, OrderDraft, TradeMarket } from '../spot-trade-types';

/**
 * XUI-4: places a spot order (SPT-2, SPT-3). The form's checks run first (`draftIssue`); a
 * refused draft never reaches the API. One `Idempotency-Key` per attempt, kept across retries of
 * the same order so a repeat returns the first result (XAP-2); `reset()` after a success or a
 * change of the draft makes a new one.
 */
export function usePlaceSpotOrder() {
  const submitting = ref(false);
  const failure = ref<ApiFailure | null>(null);
  /** The form's own refusal, shown before anything is sent. */
  const issue = ref<DraftIssue | null>(null);
  let key = crypto.randomUUID();

  function reset() {
    key = crypto.randomUUID();
    failure.value = null;
    issue.value = null;
  }

  async function submit(
    symbol: string,
    draft: OrderDraft,
    market: TradeMarket,
    base: AssetFunds | null,
    quote: AssetFunds | null,
  ): Promise<SpotOrder | null> {
    failure.value = null;
    issue.value = draftIssue(draft, market, base, quote);
    if (issue.value) return null;
    const limit = draft.kind === 'LIMIT';
    const byQuote = !limit && draft.side === 'BUY';
    submitting.value = true;
    try {
      const order = await placeSpotOrder(
        {
          symbol,
          side: draft.side,
          type: draft.kind,
          ...(limit
            ? { timeInForce: draft.tif as PlaceSpotOrderInputBodyTimeInForce, price: draft.price.trim() }
            : {}),
          ...(byQuote ? { quoteQuantity: draft.quoteQuantity.trim() } : { quantity: draft.quantity.trim() }),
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
