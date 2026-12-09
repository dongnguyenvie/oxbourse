import type { FuturesPosition } from '~/core/api/__generated__/member/models';
import { parseScaled } from './margin-input';

/** A signed decimal string × 10^scale (digits past `scale` dropped toward zero); `null` when it does not read. */
function signedMinor(text: string | null | undefined, scale: number): bigint | null {
  if (text === null || text === undefined) return null;
  const t = text.trim();
  const negative = t.startsWith('-');
  const body = negative ? t.slice(1) : t;
  const [whole = '0', frac = ''] = body.split('.');
  const v = parseScaled(frac ? `${whole}.${frac.slice(0, scale)}` : whole, scale);
  if (v === null) return null;
  return negative ? -v : v;
}

/**
 * XUI-22: the cross account's margin ratio (RSK-51) in basis points, rounded up, from the member's
 * cross positions (FUT-14) and the futures wallet's available balance:
 * Σ maintenance margin / (available + Σ (margin + unrealized PnL)), on scaled integers (XUI-7).
 * `null` with no open cross position or a figure missing; a non-positive equity reads as 10 000 bps
 * (the account is liquidatable).
 */
export function accountRatioBps(
  positions: FuturesPosition[],
  availableMinor: bigint,
  scale: number,
): number | null {
  const cross = positions.filter((p) => p.marginType === 'CROSS' && p.direction !== 'FLAT');
  if (!cross.length) return null;
  let maintenance = 0n;
  let equity = availableMinor;
  for (const p of cross) {
    const mm = signedMinor(p.maintenanceMargin, scale);
    const margin = signedMinor(p.margin, scale);
    const pnl = signedMinor(p.unrealizedPnl ?? '0', scale);
    if (mm === null || margin === null || pnl === null) return null;
    maintenance += mm;
    equity += margin + pnl;
  }
  if (equity <= 0n) return 10_000;
  return Number((maintenance * 10_000n + equity - 1n) / equity);
}
