/**
 * Public API of the "binary" feature (R4, ENG-458): the only entry point for code outside
 * this folder. Import from '~/features/binary', never from a file inside it. Add an export when
 * another feature, a view or a layout needs it.
 *
 * Do not re-export side-effect, heavy or server-only files (plugins, ag-grid
 * registration, anything that touches `process.server`): import those by path
 * where they are needed, so the barrel stays cheap and cycle-free.
 */
export { default as BinaryAccountBar } from './components/binary-account-bar.vue';
export { default as BinaryOrderForm } from './components/binary-order-form.vue';
export { default as BinaryOrderList } from './components/binary-order-list.vue';
export { default as BinaryRoundPanel } from './components/binary-round-panel.vue';
export { default as BinaryRoundHistory } from './components/binary-round-history.vue';
export { useBinaryAccount } from './composables/use-binary-account';
export { useBinaryOrders } from './composables/use-binary-orders';
export { useBinaryRounds } from './composables/use-binary-rounds';
export { useNow } from './composables/use-now';
export { ROUND_LENGTHS, baseOfIndex, binarySymbolCode } from './binary-types';
export type { BinaryBook, BinaryOrderRow, BinaryRoundRow, RoundLength } from './binary-types';
