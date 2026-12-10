/**
 * Rules of the futures screen with no runtime import, so `apps/web/tests` runs them under plain
 * Node (XUI-23).
 */

/** The index symbol a perp is priced from, whose index candles its chart draws (MKD-30). */
export function indexSymbolOf(symbol: string, baseCode: string, settleCode: string | null): string {
  return settleCode ? `${baseCode}${settleCode}` : symbol.replace(/PERP$/, '');
}

/** An order the member can still cancel: resting, in flight, or waiting for its trigger (FUT-18). */
export function isCancellable(status: string): boolean {
  return ['UNTRIGGERED', 'PENDING', 'NEW', 'PARTIALLY_FILLED'].includes(status);
}

// SPT-12 reject reasons of the shared engine; an unknown or missing one shows the generic text.
const REJECT_REASONS = [
  'duplicate_order',
  'zero_size',
  'zero_price',
  'overflow',
  'post_only_would_take',
  'fok_unfillable',
  'no_liquidity',
  'deadline_passed',
  'unknown_symbol',
  'malformed',
  'engine_unavailable',
] as const;

/** The key under `futuresTrade.form.rejectReasons` for an order answered `REJECTED`. */
export function rejectReasonKey(reason: string | null | undefined): string {
  return REJECT_REASONS.find((r) => r === reason) ?? 'unknown';
}

/**
 * XAP-2: one `Idempotency-Key` per body. A retry of the same body keeps the key, so it returns the
 * first result; an edited body gets a new one; `renew()` after a success, a reset or an
 * `IDEMPOTENCY_CONFLICT`, so no refusal leaves the form unable to send.
 */
export function createAttemptKey(newKey: () => string = () => crypto.randomUUID()) {
  let key = newKey();
  let sent: string | null = null;
  return {
    keyFor(body: unknown): string {
      const fingerprint = JSON.stringify(body);
      if (sent !== null && sent !== fingerprint) key = newKey();
      sent = fingerprint;
      return key;
    },
    renew() {
      key = newKey();
      sent = null;
    },
  };
}
