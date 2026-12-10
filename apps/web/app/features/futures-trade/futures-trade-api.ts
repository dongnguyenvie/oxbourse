import { getFuturesDepth } from '~/core/api/__generated__/member/futures/futures';

/** The depth snapshot of MKD-12 for `OrderBookPanel.loadSnapshot` (FUT-20): levels in ticks and lots. */
export async function fetchPerpDepth(symbol: string) {
  const { depth } = await getFuturesDepth({ symbol });
  return {
    lastUpdateId: depth.lastUpdateId,
    bids: depth.bids.map(([p = '0', q = '0']) => [p, q] as [string, string]),
    asks: depth.asks.map(([p = '0', q = '0']) => [p, q] as [string, string]),
  };
}
