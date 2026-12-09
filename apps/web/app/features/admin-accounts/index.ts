/**
 * Public API of the `admin-accounts` feature (R4, ENG-458): code outside `features/admin-accounts/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { default as AdminAccountsInviteDialog } from './components/invite-dialog.vue';
export { useAdminAccounts } from './composables/use-admin-accounts';
export type { AdminAccountRow } from './composables/use-admin-accounts';
