import type { SpotMarket } from '~/core/api/__generated__/member/models';

/** A spot market as the screen needs it: the API's filters (SPT-10) plus the assets' display. */
export type TradeMarket = SpotMarket;

export type OrderSide = 'BUY' | 'SELL';
export type OrderKind = 'LIMIT' | 'MARKET';
export type OrderTif = 'GTC' | 'IOC' | 'FOK' | 'POST_ONLY';

/** What the member typed in the order form; every number stays a decimal string (XUI-7). */
export interface OrderDraft {
  side: OrderSide;
  kind: OrderKind;
  tif: OrderTif;
  price: string;
  quantity: string;
  /** A market buy spends this much quote (SPT-2). */
  quoteQuantity: string;
}

/** The ledger side of one asset in the member's spot wallet: minor units and the decimals. */
export interface AssetFunds {
  code: string;
  scale: number;
  availableMinor: bigint;
}

/** A reason the form refuses before sending; the key is under `spotTrade.form.errors`. */
export type DraftIssue =
  | 'PRICE_REQUIRED'
  | 'QUANTITY_REQUIRED'
  | 'QUOTE_REQUIRED'
  | 'TICK_OFF'
  | 'LOT_OFF'
  | 'INVALID_QUOTE'
  | 'BELOW_MINIMUM'
  | 'NOT_ENOUGH';

/** One line of the balances tab: the spot wallet's amounts, already formatted from decimal strings. */
export interface TradeBalanceRow {
  code: string;
  available: string;
  locked: string;
}
