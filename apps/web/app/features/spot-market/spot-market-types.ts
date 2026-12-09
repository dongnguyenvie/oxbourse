/** A price level as the depth frames carry it: `[price in ticks, qty in lots]`, decimal strings. */
export type RawLevel = [string, string];

/** `depth.<symbol>` diff frame data (MKD-13). */
export interface DepthDiff {
  U: number;
  u: number;
  b: RawLevel[];
  a: RawLevel[];
}

/** Top-of-book snapshot (MKD-12, MKD-13). */
export interface DepthSnapshot {
  lastUpdateId: number;
  bids: RawLevel[];
  asks: RawLevel[];
}

/** `trades.<symbol>` frame data (MKD-13). */
export interface TradeFrame {
  id: number;
  price: string;
  qty: string;
  /** The taker's side (MKD-25). */
  side: 'buy' | 'sell';
}

/** `ticker.<symbol>` frame data (MKD-25); prices are decimal strings. */
export interface TickerFrame {
  symbol: string;
  last: string | null;
  bid: string | null;
  ask: string | null;
  change24hPct: string | null;
  tsMs: number;
}

/** Sizes of one symbol: decimal strings such as `0.01` and `0.001`. */
export interface MarketScale {
  tickSize: string;
  lotSize: string;
}

/** A level ready to render: decimals, plus the cumulative size for the depth bar. */
export interface BookRow {
  price: string;
  qty: string;
  total: string;
  /** 0..1 share of the deepest cumulative size on screen. */
  depth: number;
}

export interface TradeRow {
  id: number;
  price: string;
  qty: string;
  takerSide: 'buy' | 'sell';
}
