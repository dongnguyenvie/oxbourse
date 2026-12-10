/**
 * Public API of the `admin-binary` feature (R4, ENG-458): code outside `features/admin-binary/` imports
 * only from here.
 */
export { default as AdminBinarySymbolDialog } from './components/symbol-dialog.vue';
export { formatDecimal, formatMinor } from './composables/binary-money';
export { ROUND_STATUSES, useBinaryAdmin } from './composables/use-binary-admin';
export type { BinaryPool, BinaryRoundRow, BinarySymbolRow } from './composables/use-binary-admin';
