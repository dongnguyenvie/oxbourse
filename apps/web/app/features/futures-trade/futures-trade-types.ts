import type { FuturesMarket } from '~/core/api/__generated__/member/models';

/** A perp market as the screen needs it: the API's filters, leverage cap and mark price (FUT-2). */
export type PerpMarket = FuturesMarket;

export type PerpSide = 'BUY' | 'SELL';
export type PerpKind = 'LIMIT' | 'MARKET' | 'STOP_MARKET' | 'STOP_LIMIT';
/** The price a stop order watches (FUT-3). */
export type PerpWorking = 'MARK' | 'LAST';
export type PerpTif = 'GTC' | 'IOC' | 'FOK' | 'POST_ONLY';

/** What the member typed in the futures order form; every number stays a decimal string (XUI-7). */
export interface PerpDraft {
  side: PerpSide;
  kind: PerpKind;
  tif: PerpTif;
  price: string;
  quantity: string;
  reduceOnly: boolean;
  /** Whole number, 1 up to the market's max leverage (RSK-10). */
  leverage: number;
  /** Trigger price of a stop order (FUT-18); ignored for `LIMIT` / `MARKET`. */
  stopPrice: string;
  workingType: PerpWorking;
  /** Attached take-profit and stop-loss prices, empty for none (FUT-8). */
  takeProfit: string;
  stopLoss: string;
}

/** The futures wallet in the settle asset: minor units and the decimals. */
export interface SettleFunds {
  code: string;
  scale: number;
  availableMinor: bigint;
}

/** A reason the form refuses before sending; the key is under `futuresTrade.form.issues`. */
export type PerpIssue =
  | 'PRICE_REQUIRED'
  | 'QUANTITY_REQUIRED'
  | 'TICK_OFF'
  | 'LOT_OFF'
  | 'BELOW_MINIMUM'
  | 'LEVERAGE_OFF'
  | 'NOT_ENOUGH'
  | 'STOP_REQUIRED'
  | 'STOP_TICK_OFF'
  | 'TP_TICK_OFF'
  | 'SL_TICK_OFF'
  | 'TP_SIDE'
  | 'SL_SIDE';
