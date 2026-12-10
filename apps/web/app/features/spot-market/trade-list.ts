// XUI-31: the recent trades list. Newest first, at most `MAX_TRADES`; a trade already listed is
// replaced, not doubled. No `~` import, so `node --test` loads it as is.
import type { TradeRow } from './spot-market-types.ts';

export const MAX_TRADES = 50;

/** `arrived` is oldest first, as the stream sends them. */
export function mergeTrades(list: readonly TradeRow[], arrived: readonly TradeRow[]): TradeRow[] {
  const fresh = new Map(arrived.map((trade) => [trade.id, trade]));
  return [...[...fresh.values()].reverse(), ...list.filter((trade) => !fresh.has(trade.id))].slice(
    0,
    MAX_TRADES,
  );
}
