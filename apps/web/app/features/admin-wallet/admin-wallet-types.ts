import type { AdminWithdrawal, AdminListWithdrawalsStatus } from '~/core/api/__generated__/admin/models';

/** Staff withdrawal rows (XAD-30, WAL-21), as the admin-wallet operations return them. */
export type AdminWithdrawalRow = AdminWithdrawal;
export type AdminWithdrawalStatus = AdminListWithdrawalsStatus;

/** The states the queue filters on, queue first. */
export const WITHDRAWAL_STATUSES: AdminWithdrawalStatus[] = [
  'REQUESTED',
  'APPROVED',
  'SIGNING',
  'BROADCAST',
  'CONFIRMED',
  'REJECTED',
  'FAILED',
];
