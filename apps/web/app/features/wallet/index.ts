/**
 * Public API of the "wallet" feature (R4, ENG-458): the only entry point for code outside
 * this folder. Import from '~/features/wallet', never from a file inside it. Add an export when
 * another feature, a view or a layout needs it.
 *
 * Do not re-export side-effect, heavy or server-only files (plugins, ag-grid
 * registration, anything that touches `process.server`): import those by path
 * where they are needed, so the barrel stays cheap and cycle-free.
 */
export { default as WalletAddressBook } from './components/wallet-address-book.vue';
export { default as WalletBalances } from './components/wallet-balances.vue';
export { default as WalletDepositDialog } from './components/wallet-deposit-dialog.vue';
export { default as WalletWithdrawDialog } from './components/wallet-withdraw-dialog.vue';
export { default as WalletWithdrawals } from './components/wallet-withdrawals.vue';
export { default as WalletTransferDialog } from './components/wallet-transfer-dialog.vue';
export { useWallet } from './composables/use-wallet';
export { useWithdrawals } from './composables/use-withdrawals';
export { WALLET_TYPES } from './wallet-types';
export type { WalletAsset, WalletBalanceRow, WalletType } from './wallet-types';
