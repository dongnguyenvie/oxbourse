/**
 * Spot vocabularies. Stored as strings in the database; the Rust API mirrors them in enums.rs.
 */

/** Spot order status (SPT-12) (TODO: spec reference). */
export enum SpotOrderStatus {
  PENDING = 'PENDING',
  NEW = 'NEW',
  PARTIALLY_FILLED = 'PARTIALLY_FILLED',
  FILLED = 'FILLED',
  CANCELED = 'CANCELED',
  EXPIRED = 'EXPIRED',
  REJECTED = 'REJECTED',
}

/** Spot order side (SPT-2) (TODO: spec reference). */
export enum SpotOrderSide {
  BUY = 'BUY',
  SELL = 'SELL',
}

/** Spot order type (SPT-2) (TODO: spec reference). */
export enum SpotOrderType {
  LIMIT = 'LIMIT',
  MARKET = 'MARKET',
}

/** Spot time in force of a limit order (SPT-2) (TODO: spec reference). */
export enum SpotTimeInForce {
  GTC = 'GTC',
  IOC = 'IOC',
  FOK = 'FOK',
  POST_ONLY = 'POST_ONLY',
}

/** Spot market status (SPT-9) (TODO: spec reference). */
export enum SpotMarketStatus {
  TRADING = 'TRADING',
  HALTED = 'HALTED',
}
