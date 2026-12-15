/**
 * What the answer to a close order says about the position (FUT-12, XAP-5, XUI-34). No runtime
 * import, so `apps/web/tests` runs it under plain Node.
 *
 * An order answered `FILLED` filled the quantity it was sent with; that is not proof that the whole
 * current position is flat (the position may have changed since), so the screen reloads positions
 * and balances before it says more.
 */
export type CloseOutcomeKind =
  /** The engine refused it: `rejectReason` says why. */
  | 'REJECTED'
  /** Accepted or still in flight (`PENDING`, `NEW`): no fill is known yet. */
  | 'WAITING'
  /** Some of it filled; the rest is working or was left unfilled. */
  | 'PARTIAL'
  /** The order filled in full. */
  | 'FILLED'
  /** It ended with nothing filled (`EXPIRED`, `CANCELED`): the position is not closed. */
  | 'NOT_CLOSED';

export interface CloseAnswer {
  status: string;
  rejectReason?: string | null;
  executedQuantity?: string | null;
}

export interface CloseOutcome {
  kind: CloseOutcomeKind;
  /**
   * The attempt has ended for good: a retry is a new attempt with a new `Idempotency-Key` and the
   * current quantity. An unresolved one (waiting, partial and still working) keeps its key.
   */
  resolved: boolean;
}

/** Whether a decimal string has a non-zero digit. */
function filled(quantity: string | null | undefined): boolean {
  return /[1-9]/.test(quantity ?? '');
}

/** The outcome of the order a close returned. */
export function closeOutcome(order: CloseAnswer): CloseOutcome {
  switch (order.status) {
    case 'REJECTED':
      return { kind: 'REJECTED', resolved: true };
    case 'FILLED':
      return { kind: 'FILLED', resolved: true };
    case 'PARTIALLY_FILLED':
      return { kind: 'PARTIAL', resolved: false };
    case 'EXPIRED':
    case 'CANCELED':
      return filled(order.executedQuantity)
        ? { kind: 'PARTIAL', resolved: true }
        : { kind: 'NOT_CLOSED', resolved: true };
    default:
      // PENDING, NEW (and an untriggered order, which a market close never is)
      return { kind: 'WAITING', resolved: false };
  }
}
