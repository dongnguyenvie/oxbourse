// XUI-31: what the order book draws. Each side is always `BOOK_ROWS` slots, padded with empty ones
// away from the spread, so the panel never changes height. The depth bars share one scale that
// moves only when the book outgrows it or falls far below it. A level that is new or changed size
// is marked for a short highlight. No `~` import, so `node --test` loads it as is.
import { scaleCount } from './decimal.ts';
import type { MarketScale } from './spot-market-types.ts';

export const BOOK_ROWS = 12;
/** How long a changed level stays highlighted. */
export const FLASH_MS = 600;

/** A level as the book keeps it: `[price in ticks, qty in lots]`, best first. */
export type Level = [bigint, bigint];

export interface LadderRow {
  price: string;
  qty: string;
  total: string;
  /** 0..1 of the shared depth scale. */
  depth: number;
  /** 0 = steady; otherwise a number that is new for each change, so the highlight replays. */
  flash: number;
}

export interface LadderSlot {
  /** The price for a level (the row keeps its element while it moves), `empty-<n>` for padding. */
  key: string;
  row: LadderRow | null;
}

export interface Ladder {
  /** Top to bottom: padding, then the farthest ask down to the best. */
  asks: LadderSlot[];
  /** Top to bottom: the best bid first, then padding. */
  bids: LadderSlot[];
}

interface Seen {
  qty: bigint;
  flash: number;
  at: number;
}

export function emptyLadder(): Ladder {
  const side = () => Array.from({ length: BOOK_ROWS }, (_, i) => ({ key: `empty-${i}`, row: null }));
  return { asks: side(), bids: side() };
}

/**
 * The depth scale after seeing a book whose deepest side holds `deepest` lots: unchanged while that
 * fits in it and fills at least 40% of it, else `deepest` plus a quarter of headroom.
 */
export function nextDepthScale(current: bigint, deepest: bigint): bigint {
  if (deepest <= current && deepest * 5n >= current * 2n) return current;
  return deepest + deepest / 4n;
}

/** Builds successive ladders of one market and grouping; `reset` before showing another. */
export function createLadderBuilder() {
  let depthScale = 0n;
  let flashes = 0;
  /** Levels of the last ladder by `side:price`; `null` until one was built, so the first never flashes. */
  let seen: Map<string, Seen> | null = null;

  function reset() {
    depthScale = 0n;
    seen = null;
  }

  function build(bids: Level[], asks: Level[], scale: MarketScale, now: number): Ladder {
    const shownBids = bids.slice(0, BOOK_ROWS);
    const shownAsks = asks.slice(0, BOOK_ROWS);
    const sum = (levels: Level[]) => levels.reduce((total, [, qty]) => total + qty, 0n);
    const bidSum = sum(shownBids);
    const askSum = sum(shownAsks);
    const deepest = bidSum > askSum ? bidSum : askSum;
    if (deepest > 0n) depthScale = nextDepthScale(depthScale, deepest);
    const next = new Map<string, Seen>();

    function slots(levels: Level[], side: 'bid' | 'ask'): LadderSlot[] {
      let running = 0n;
      return levels.map(([price, qty]) => {
        running += qty;
        const id = `${side}:${price}`;
        const before = seen?.get(id);
        let flash = 0;
        let at = 0;
        if (seen && before?.qty !== qty) {
          flash = ++flashes;
          at = now;
        } else if (before && before.flash && now - before.at < FLASH_MS) {
          ({ flash, at } = before);
        }
        next.set(id, { qty, flash, at });
        const text = scaleCount(price, scale.tickSize);
        return {
          key: text,
          row: {
            price: text,
            qty: scaleCount(qty, scale.lotSize),
            total: scaleCount(running, scale.lotSize),
            depth: depthScale ? Number((running * 10_000n) / depthScale) / 10_000 : 0,
            flash,
          },
        };
      });
    }

    const bidSlots = slots(shownBids, 'bid');
    const askSlots = slots(shownAsks, 'ask').reverse();
    seen = next;
    const blank = emptyLadder();
    return {
      asks: [...blank.asks.slice(askSlots.length), ...askSlots],
      bids: [...bidSlots, ...blank.bids.slice(bidSlots.length)],
    };
  }

  return { build, reset };
}
