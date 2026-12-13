import type { BinaryRoundStatus } from '@repo/core';

/** BIN-19: a round only moves forward; `settled` and `void` are both final. */
const RANK: Record<`${BinaryRoundStatus}`, number> = {
  scheduled: 0,
  open: 1,
  locked: 2,
  settling: 3,
  settled: 4,
  void: 4,
};

interface Mergeable {
  status: string;
  /** Minor units as digits. */
  upStake: string;
  downStake: string;
}

const larger = (a: string, b: string) => (BigInt(a) > BigInt(b) ? a : b);
const rank = (status: string) => RANK[status as `${BinaryRoundStatus}`] ?? 0;

interface RoundOfOrder {
  roundId: string;
  roundStatus?: string | null;
  openPrice?: string | null;
  closePrice?: string | null;
}

interface RoundFrame {
  id: string;
  status: string;
  openPrice?: string | null;
  closePrice?: string | null;
}

/**
 * XUI-26: no `binary.order` is sent when a round locks (BIN-25), so an order takes its round's
 * status and prices from the round frame. Returns the order unchanged (same object) when the
 * frame is of another round or would move the round back (BIN-19).
 */
export function followRound<T extends RoundOfOrder>(order: T, round: RoundFrame): T {
  if (order.roundId !== round.id) return order;
  if (order.roundStatus && rank(round.status) < rank(order.roundStatus)) return order;
  const openPrice = round.openPrice ?? order.openPrice ?? null;
  const closePrice = round.closePrice ?? order.closePrice ?? null;
  if (
    order.roundStatus === round.status &&
    order.openPrice === openPrice &&
    order.closePrice === closePrice
  ) {
    return order;
  }
  return { ...order, roundStatus: round.status, openPrice, closePrice };
}

/**
 * BIN-25: frames of concurrent changes may arrive out of order. The round never moves back to an
 * earlier status, and its totals never drop (a stake cannot be cancelled, BIN-11).
 */
export function mergeRound<T extends Mergeable>(known: T | undefined, next: T): T {
  if (!known) return next;
  const newer = next.status === known.status || rank(next.status) > rank(known.status) ? next : known;
  return {
    ...newer,
    upStake: larger(known.upStake, next.upStake),
    downStake: larger(known.downStake, next.downStake),
  };
}

/** MKD-21: true when `event` is the `gap` notice of `stream`: frames of it were dropped. */
export function isGapOf(event: { type: string; data?: unknown }, stream: string): boolean {
  return event.type === 'gap' && (event.data as { stream?: unknown } | undefined)?.stream === stream;
}
