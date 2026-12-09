import { getSpotDepth } from '~/core/api/__generated__/member/spot/spot';

/** The depth snapshot of MKD-12 for `OrderBookPanel.loadSnapshot` (SPT-28): levels in ticks and lots. */
export async function fetchDepthSnapshot(symbol: string) {
  const out = await getSpotDepth({ symbol });
  return {
    lastUpdateId: out.lastUpdateId,
    bids: out.bids.map(([p = '0', q = '0']) => [p, q] as [string, string]),
    asks: out.asks.map(([p = '0', q = '0']) => [p, q] as [string, string]),
  };
}
