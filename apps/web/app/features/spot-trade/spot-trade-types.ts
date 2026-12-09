import type {
  PlaceSpotOrderInputBodySide,
  PlaceSpotOrderInputBodyType,
  SpotMarket,
  SpotOrderTimeInForce,
} from '~/core/api/__generated__/member/models';

/** A spot market as the screen needs it: the API's filters (SPT-10) plus the assets' display. */
export type TradeMarket = SpotMarket;

/** The generated request enums (ENG-131, ENG-230). */
export type OrderSide = PlaceSpotOrderInputBodySide;
export type OrderKind = PlaceSpotOrderInputBodyType;
export type OrderTif = NonNullable<SpotOrderTimeInForce>;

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

/** A reason the form refuses before sending; the key is under `spotTrade.form.issues`. */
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
