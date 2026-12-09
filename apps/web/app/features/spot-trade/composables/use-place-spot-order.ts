import { ref } from 'vue';
import { ErrorCode } from '@repo/core';
import { placeSpotOrder } from '~/core/api/__generated__/member/spot/spot';
import type {
  PlaceSpotOrderInputBody,
  PlaceSpotOrderInputBodyTimeInForce,
  SpotOrder,
} from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { draftIssue } from '../order-validation';
import type { AssetFunds, DraftIssue, OrderDraft, TradeMarket } from '../spot-trade-types';

/**
 * XUI-4: places a spot order (SPT-2, SPT-3). The form's checks run first (`draftIssue`); a
 * refused draft never reaches the API. One `Idempotency-Key` per order, kept across retries of
 * the same body so a repeat returns the first result (XAP-2); a different body (the draft was
 * edited), a success, an `IDEMPOTENCY_CONFLICT` or `reset()` makes a new key, so no refusal
 * leaves the form unable to send.
 */
export function usePlaceSpotOrder() {
  const submitting = ref(false);
  const failure = ref<ApiFailure | null>(null);
  /** The form's own refusal, shown before anything is sent. */
  const issue = ref<DraftIssue | null>(null);
  let key = crypto.randomUUID();
  /** The body the current key was last sent with. */
  let keyBody: string | null = null;

  function renewKey() {
    key = crypto.randomUUID();
    keyBody = null;
  }

  function reset() {
    renewKey();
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
      const body: PlaceSpotOrderInputBody = {
        symbol,
        side: draft.side,
        type: draft.kind,
        ...(limit
          ? {
              // The generated enum carries an index signature, so the draft's union needs this cast (ENG-131).
              timeInForce: draft.tif as PlaceSpotOrderInputBodyTimeInForce,
              price: draft.price.trim(),
            }
          : {}),
        ...(byQuote ? { quoteQuantity: draft.quoteQuantity.trim() } : { quantity: draft.quantity.trim() }),
      };
      const fingerprint = JSON.stringify(body);
      if (keyBody !== null && keyBody !== fingerprint) key = crypto.randomUUID();
      keyBody = fingerprint;
      const { order } = await placeSpotOrder(body, { headers: { 'Idempotency-Key': key } });
      renewKey();
      return order;
    } catch (e) {
      failure.value = errorFailure(e);
      if (failure.value.code === ErrorCode.IDEMPOTENCY_CONFLICT) renewKey();
      return null;
    } finally {
      submitting.value = false;
    }
  }

  return { submitting, failure, issue, submit, reset };
}
