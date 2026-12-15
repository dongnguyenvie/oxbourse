/**
 * Public API of the "futures-trade" feature (R4, ENG-458): the only entry point for code outside
 * this folder. Import from '~/features/futures-trade', never from a file inside it. Add an export when
 * another feature, a view or a layout needs it.
 *
 * Do not re-export side-effect, heavy or server-only files (plugins, ag-grid
 * registration, anything that touches `process.server`): import those by path
 * where they are needed, so the barrel stays cheap and cycle-free.
 */
export { default as FuturesModeControls } from './components/futures-mode-controls.vue';
export { default as FuturesOpenOrders } from './components/futures-open-orders.vue';
export { default as FuturesOrderForm } from './components/futures-order-form.vue';
export { default as MarketBrackets } from './components/market-brackets.vue';
export { default as PerpMarketPicker } from './components/perp-market-picker.vue';
export { useFuturesLive } from './composables/use-futures-live';
export { useFuturesModes } from './composables/use-futures-modes';
export { useFuturesOpenOrders } from './composables/use-futures-open-orders';
export { usePerpMarkets } from './composables/use-perp-markets';
export { indexSymbolOf, rejectReasonKey } from './futures-rules';
export { fetchPerpDepth } from './futures-trade-api';
export type { PerpMarket, PerpSide, SettleFunds } from './futures-trade-types';
