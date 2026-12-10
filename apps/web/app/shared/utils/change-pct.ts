/**
 * A 24h change in percent (`stats24h.priceChangePct`, a decimal string) as `+2.41%` / `-3.08%`,
 * with its direction for the up / down colour; `null` for a market that did not trade.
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
