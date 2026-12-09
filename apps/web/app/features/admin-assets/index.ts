/**
 * Public API of the `admin-assets` feature (R4, ENG-458): code outside `features/admin-assets/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { useAdminAssets } from './composables/use-admin-assets';
export type { AdminAsset } from './composables/use-admin-assets';
export { formatUnits, parseUnits } from './units';
