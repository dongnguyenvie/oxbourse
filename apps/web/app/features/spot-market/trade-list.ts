// XUI-31 / XUI-32: the recent trades list. Newest first by trade id (MKD-31: the snapshot and the
// stream number a trade alike), at most `MAX_TRADES`; a trade already listed is replaced, not
// doubled. No `~` import, so `node --test` loads it as is.
import type { TradeRow } from './spot-market-types.ts';

export const MAX_TRADES = 50;

/** `arrived` is a batch of stream frames or a snapshot, in any order, over or under `list`. */
export function mergeTrades(list: readonly TradeRow[], arrived: readonly TradeRow[]): TradeRow[] {
  const byId = new Map([...list, ...arrived].map((trade) => [trade.id, trade]));
  return [...byId.values()].sort((a, b) => b.id - a.id).slice(0, MAX_TRADES);
}
