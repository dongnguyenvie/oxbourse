/**
 * Public API of the `marketing` feature (R4, ENG-458): code outside `features/marketing/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { usePublicSeo } from './composables/use-public-seo';
export { fetchMaintenance } from './maintenance-api';
export type { MaintenanceState } from './maintenance-api';
export { unsubscribeMarketingEmail } from './unsubscribe-api';
