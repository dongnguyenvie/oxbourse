import type { DepthDiff, DepthSnapshot, RawLevel } from './spot-market-types';

/**
 * The client side of MKD-12: a snapshot with `lastUpdateId`, then diffs applied in order. A diff
 * applies when `U <= lastUpdateId + 1 <= u`; an older one is dropped; a gap asks for a resync.
 * Levels are kept in integer ticks / lots (BigInt) so merging is exact.
 */
export interface BookState {
  lastUpdateId: number;
  bids: Map<bigint, bigint>;
  asks: Map<bigint, bigint>;
}

export type ApplyResult = 'applied' | 'stale' | 'gap';

export function emptyBook(): BookState {
  return { lastUpdateId: 0, bids: new Map(), asks: new Map() };
}

function setLevels(side: Map<bigint, bigint>, levels: RawLevel[], replace: boolean) {
  if (replace) side.clear();
  for (const [price, qty] of levels) {
    const q = BigInt(qty);
    if (q === 0n) side.delete(BigInt(price));
    else side.set(BigInt(price), q);
  }
}

export function applySnapshot(book: BookState, snapshot: DepthSnapshot) {
  setLevels(book.bids, snapshot.bids, true);
  setLevels(book.asks, snapshot.asks, true);
  book.lastUpdateId = snapshot.lastUpdateId;
}

export function applyDiff(book: BookState, diff: DepthDiff): ApplyResult {
  const next = book.lastUpdateId + 1;
  if (diff.u < next) return 'stale';
  if (diff.U > next) return 'gap';
  setLevels(book.bids, diff.b, false);
  setLevels(book.asks, diff.a, false);
  book.lastUpdateId = diff.u;
  return 'applied';
}

/** Levels sorted best first; `step` (ticks, >= 1) groups: bids floor, asks ceil. */
export function groupedLevels(
  side: Map<bigint, bigint>,
  isBid: boolean,
  step: bigint,
  limit: number,
): [bigint, bigint][] {
  const grouped = new Map<bigint, bigint>();
  for (const [price, qty] of side) {
    const rem = price % step;
    const bucket = rem === 0n ? price : isBid ? price - rem : price + (step - rem);
    grouped.set(bucket, (grouped.get(bucket) ?? 0n) + qty);
  }
  const sorted = [...grouped].sort((x, y) => (x[0] === y[0] ? 0 : x[0] > y[0] === isBid ? -1 : 1));
  return sorted.slice(0, limit);
}
