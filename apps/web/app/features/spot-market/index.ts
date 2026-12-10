/**
 * Public API of the "spot-market" feature (R4, ENG-458): the only entry point for code outside
 * this folder. Import from '~/features/spot-market', never from a file inside it.
 */
export { default as OrderBookPanel } from './components/order-book-panel.vue';
export { default as RecentTradesPanel } from './components/recent-trades-panel.vue';
export { useIndexPrice } from './composables/use-index-price';
export { useTicker } from './composables/use-ticker';
export type { DepthSnapshot, MarketScale } from './spot-market-types';
