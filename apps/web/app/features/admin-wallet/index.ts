/**
 * Public API of the `admin-wallet` feature (R4, ENG-458): code outside `features/admin-wallet/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { useWithdrawalsQueue } from './composables/use-withdrawals-queue';
export { WITHDRAWAL_STATUSES } from './admin-wallet-types';
export type { AdminWithdrawalRow, AdminWithdrawalStatus } from './admin-wallet-types';
