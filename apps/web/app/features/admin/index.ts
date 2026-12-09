/**
 * Public API of the `admin` feature (R4, ENG-458): code outside `features/admin/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code: `ag-grid.ts`
 * and `components/data-grid.vue` (AG Grid, ~670 kB) are imported by path from the grid views.
 */
export { adminCall } from './admin-client';
export {
  ACTION_PERMISSION,
  REPORT_REASON_SANCTION,
  SANCTION_REASONS,
  SANCTION_RULES,
  availableActions,
} from './admin-moderation';
export { screenPermission } from './admin-permissions';
export { default as AdminConfirmDialog } from './components/confirm-dialog.vue';
export { default as AdminJsonDiff } from './components/json-diff.vue';
export { default as AdminSignInCodeForm } from './components/sign-in/code-form.vue';
export { default as AdminSignInCredentialsStep } from './components/sign-in/credentials-step.vue';
export { default as AdminSignInEnrolStep } from './components/sign-in/enrol-step.vue';
export { default as AdminSignInRecoveryCodes } from './components/sign-in/recovery-codes.vue';
export { useAdminAccount } from './composables/use-admin-account';
export { useAdminErrorMessage } from './composables/use-admin-error-message';
export { useAdminFormat } from './composables/use-admin-format';
export { useAdminPermissions } from './composables/use-admin-permissions';
export { useCursorPages } from './composables/use-cursor-pages';
export {
  adminSignIn,
  adminSignOut,
  adminTotpSetup,
  adminVerifyTotp,
  restoreAdminSession,
  setAdminSessionExpiredHandler,
} from './session/admin-session';
export { useAdminSessionStore } from './session/admin-session-store';
export type { AdminTotpSetup } from './session/admin-session-types';
