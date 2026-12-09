import type {
  AdminLedgerAdjustmentsStatus,
  LedgerAdjustment,
  LedgerAdjustmentSide,
  LedgerBalance,
  LedgerBook,
  LedgerHistoryItem,
  LedgerReconciliationDrift,
  LedgerReconciliationRun,
  LedgerWalletType,
} from '~/core/api/__generated__/admin/models';

/** Staff ledger rows (XAD-31), as the admin-ledger operations return them. */
export type AdminLedgerBalance = LedgerBalance;
export type AdminLedgerEntry = LedgerHistoryItem;
export type AdminReconciliationRun = LedgerReconciliationRun;
export type AdminReconciliationDrift = LedgerReconciliationDrift;
export type AdminLedgerAdjustment = LedgerAdjustment;
export type AdminLedgerBook = LedgerBook;
export type AdminLedgerWalletType = LedgerWalletType;
export type AdminLedgerAdjustmentSide = LedgerAdjustmentSide;
export type AdminLedgerAdjustmentStatus = AdminLedgerAdjustmentsStatus;

/** The form of a new adjustment request; `amount` in minor units, as digits. */
export interface AdjustmentRequestForm {
  memberId: string;
  assetId: string;
  book: AdminLedgerBook;
  walletType: AdminLedgerWalletType;
  side: AdminLedgerAdjustmentSide;
  amount: string;
  reason: string;
}

export const LEDGER_BOOKS: AdminLedgerBook[] = ['real', 'paper'];
export const LEDGER_WALLET_TYPES: AdminLedgerWalletType[] = ['spot', 'futures', 'binary', 'funding'];
export const ADJUSTMENT_STATUSES: AdminLedgerAdjustmentStatus[] = ['pending', 'approved', 'rejected'];
export const ADJUSTMENT_SIDES: AdminLedgerAdjustmentSide[] = ['credit', 'debit'];

/** Minor units as digits, with thousands grouping for reading; never parsed to a float. */
export function groupDigits(value: string | null | undefined): string {
  if (!value) return '—';
  const negative = value.startsWith('-');
  const digits = negative ? value.slice(1) : value;
  const grouped = digits.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  return negative ? `−${grouped}` : grouped;
}
