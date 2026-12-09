/**
 * Public API of the `admin-users` feature (R4, ENG-458): code outside `features/admin-users/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { MEMBER_STATUSES, MEMBER_STATUS_BADGE } from './admin-users-status';
export { default as AdminUsersActionDialog } from './components/action-dialog.vue';
export { default as AdminUsersMemberStatusBadge } from './components/member-status-badge.vue';
export { useAdminUser } from './composables/use-admin-user';
export type {
  AdminUserDetail,
  AdminUserFlag,
  AdminUserPhoto,
  AdminUserReport,
  AdminUserReportMade,
  AdminUserSanction,
  AdminUserSession,
} from './composables/use-admin-user';
export { useAdminUsers } from './composables/use-admin-users';
export type { AdminUserRow } from './composables/use-admin-users';
