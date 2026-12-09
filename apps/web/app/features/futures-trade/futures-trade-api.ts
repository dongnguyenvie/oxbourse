import { getFuturesDepth } from '~/core/api/__generated__/member/futures/futures';

/** The depth snapshot of MKD-12 for `OrderBookPanel.loadSnapshot` (FUT-20): levels in ticks and lots. */
export async function fetchPerpDepth(symbol: string) {
  const out = await getFuturesDepth({ symbol });
  return {
    lastUpdateId: out.lastUpdateId,
    bids: out.bids.map(([p = '0', q = '0']) => [p, q] as [string, string]),
    asks: out.asks.map(([p = '0', q = '0']) => [p, q] as [string, string]),
  };
}
