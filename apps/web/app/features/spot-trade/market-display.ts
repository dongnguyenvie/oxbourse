/** The quote assets a spot symbol can end with; the rest of the symbol is the base. */
const QUOTE_SUFFIX = /(USDT|USDC)$/;

/** `BTCUSDT` → `{ base: 'BTC', quote: 'USDT' }`; a symbol without a known quote is all base. */
export function splitSymbol(symbol: string): { base: string; quote: string } {
  const quote = QUOTE_SUFFIX.exec(symbol)?.[1] ?? '';
  return { base: quote ? symbol.slice(0, -quote.length) : symbol, quote };
}

/**
 * A 24h change in percent (the ticker's `change24hPct`, a decimal string) as `+2.41%` / `-3.08%`,
 * with its direction for the up / down colour; `null` while the ticker has not said.
 */
export function formatChangePct(
  pct: string | null,
): { label: string; direction: 'up' | 'down' | 'flat' } | null {
  if (pct === null) return null;
  const n = Number(pct);
  if (!Number.isFinite(n)) return null;
  const direction = n > 0 ? 'up' : n < 0 ? 'down' : 'flat';
  return { label: `${n > 0 ? '+' : ''}${n.toFixed(2)}%`, direction };
}

/** The text colour of a direction: up green, down red, flat muted (web-shell *Design tokens*). */
export const DIRECTION_CLASS = { up: 'text-up', down: 'text-down', flat: 'text-muted-foreground' } as const;
