/**
 * Public API of the "spot-trade" feature (R4, ENG-458): the only entry point for code outside
 * this folder. Import from '~/features/spot-trade', never from a file inside it. Add an export when
 * another feature, a view or a layout needs it.
 *
 * Do not re-export side-effect, heavy or server-only files (plugins, ag-grid
 * registration, anything that touches `process.server`): import those by path
 * where they are needed, so the barrel stays cheap and cycle-free.
 */
export { default as SpotOrderForm } from './components/spot-order-form.vue';
export { default as SpotOrdersTabs } from './components/spot-orders-tabs.vue';
export { useSpotMarkets } from './composables/use-spot-markets';
export type { SpotMarketsState } from './composables/use-spot-markets';
export { useSpotOrders } from './composables/use-spot-orders';
export { fetchDepthSnapshot } from './spot-trade-api';
export type { AssetFunds, OrderSide, TradeBalanceRow, TradeMarket } from './spot-trade-types';
export { decimalsOf, floorToStep, formatScaled, notionalOf, parseScaled, pow10 } from './decimal';
export { default as MarketOverview } from './components/market-overview.vue';
export { default as MarketPicker } from './components/market-picker.vue';
export { default as MarketRow } from './components/market-row.vue';
export { default as MarketTape } from './components/market-tape.vue';
export { DIRECTION_CLASS, formatChangePct, splitSymbol } from './market-display';
