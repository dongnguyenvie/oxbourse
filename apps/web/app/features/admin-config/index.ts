/**
 * Public API of the `admin-config` feature (R4, ENG-458): code outside `features/admin-config/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { SEMVER_PATTERN, raisesMinimum } from './app-version';
export { useAdminAppConfig } from './composables/use-admin-app-config';
export type { AppConfig } from './composables/use-admin-app-config';
