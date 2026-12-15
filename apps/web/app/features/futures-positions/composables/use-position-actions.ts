import { reactive, ref } from 'vue';
import { ErrorCode } from '@repo/core';
import { adjustFuturesMargin, placeFuturesOrder } from '~/core/api/__generated__/member/futures/futures';
import type {
  FuturesOrder,
  FuturesPosition,
  PlaceFuturesOrderRequest,
} from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { useSessionStore } from '~/core/session/session-store';
import { closeOutcome, type CloseOutcome } from '../close-outcome';

/** One close attempt that has no final answer yet: its body and `Idempotency-Key` (XAP-2). */
interface OpenClose {
  key: string;
  body: PlaceFuturesOrderRequest;
}

/**
 * The close attempts without a final answer, by member, symbol and side. Module scope on
 * purpose: closing and reopening the dialog, or a second click after a timeout, resends the same
 * body under the same key and so returns the first result instead of closing twice (XUI-34). The
 * member is part of the key, so another account on the same tab never sees these attempts.
 * Reactive, so the dialog's "check again" state follows an attempt stored after a lost answer.
 */
const unresolved = reactive(new Map<string, OpenClose>());

/** The problem codes of a definite business refusal: the order was not created. */
const REFUSALS: readonly string[] = [
  ErrorCode.INSUFFICIENT_MARGIN,
  ErrorCode.REDUCE_ONLY_REJECTED,
  ErrorCode.VALIDATION_FAILED,
  ErrorCode.INVALID_TICK,
  ErrorCode.INVALID_LOT,
  ErrorCode.MIN_NOTIONAL,
  ErrorCode.PRICE_BAND,
  ErrorCode.MARKET_HALTED,
  ErrorCode.MARKET_REDUCE_ONLY,
  ErrorCode.NO_MARK_PRICE,
  ErrorCode.LEVERAGE_TOO_HIGH,
  ErrorCode.WOULD_IMMEDIATELY_TRIGGER,
  ErrorCode.UNAUTHENTICATED,
  // the stored body cannot be answered under its key any more: start a new attempt
  ErrorCode.IDEMPOTENCY_CONFLICT,
];

/**
 * A failure that says the order was not created. Only a known business refusal does; anything
 * else (a timeout, a 5xx from the API or a proxy, an engine error, an unknown answer) may follow
 * a stored order, so the attempt is kept.
 */
function refused(f: ApiFailure): boolean {
  return REFUSALS.includes(f.code);
}

/**
 * XUI-14, XUI-34: the two actions of a position row. Close sends a `MARKET` order on the other
 * side, for the whole quantity, `reduceOnly` (FUT-4, FUT-9: it never opens the opposite position);
 * a hedge side's close carries its `positionSide` instead, which makes it reduce-only (RSK-53,
 * XUI-22). Its answer is mapped to an outcome (`closeOutcome`). An attempt without a final answer
 * (a timeout, `PENDING`, a partial fill still working) is kept and resent as it was; one that
 * ended (filled, rejected, expired, cancelled, or refused before it was created) is dropped, so
 * the next close is a new attempt with a new key and the current quantity. Margin add / remove goes
 * to `adjustFuturesMargin` with the position's side (RSK-10, RSK-11, RSK-53), one key per attempt
 * renewed after a success (XAP-2).
 */
export function usePositionActions() {
  const session = useSessionStore();
  const submitting = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const outcome = ref<CloseOutcome | null>(null);
  const order = ref<FuturesOrder | null>(null);
  let key = crypto.randomUUID();

  function reset() {
    key = crypto.randomUUID();
    failure.value = null;
    outcome.value = null;
    order.value = null;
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

  const positionKey = (p: Pick<FuturesPosition, 'symbol' | 'positionSide'>) =>
    `${session.userId ?? ''}:${p.symbol}:${p.positionSide}`;

  /** Whether a close of this position was sent and has no final answer yet. */
  const hasOpenClose = (p: Pick<FuturesPosition, 'symbol' | 'positionSide'>) =>
    unresolved.has(positionKey(p));

  async function closeAtMarket(p: FuturesPosition): Promise<CloseOutcome | null> {
    failure.value = null;
    outcome.value = null;
    order.value = null;
    const id = positionKey(p);
    const attempt: OpenClose = unresolved.get(id) ?? {
      key: crypto.randomUUID(),
      body: {
        symbol: p.symbol,
        side: p.direction === 'LONG' ? 'SELL' : 'BUY',
        type: 'MARKET',
        quantity: p.quantity,
        ...(p.positionSide === 'BOTH' ? { reduceOnly: true } : { positionSide: p.positionSide }),
      },
    };
    submitting.value = true;
    try {
      const { order: answered } = await placeFuturesOrder(attempt.body, {
        headers: { 'Idempotency-Key': attempt.key },
      });
      const result = closeOutcome(answered);
      if (result.resolved) unresolved.delete(id);
      else unresolved.set(id, attempt);
      order.value = answered;
      outcome.value = result;
      return result;
    } catch (e) {
      failure.value = errorFailure(e);
      // a lost answer may follow a stored order: keep the attempt; a refusal created nothing
      if (refused(failure.value)) unresolved.delete(id);
      else unresolved.set(id, attempt);
      return null;
    } finally {
      submitting.value = false;
    }
  }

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

  return { submitting, failure, outcome, order, reset, hasOpenClose, closeAtMarket, adjustMargin };
}
