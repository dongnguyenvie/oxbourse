/**
 * Public API of the `marketing` feature (R4, ENG-458): code outside `features/marketing/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { default as MarketingDemoNotice } from './components/demo-notice.vue';
export { default as MarketingStoreBadges } from './components/store-badges.vue';
export { usePublicSeo } from './composables/use-public-seo';
export { useStoreLinks } from './composables/use-store-links';
export { fetchMaintenance } from './maintenance-api';
export type { MaintenanceState } from './maintenance-api';
export { unsubscribeMarketingEmail } from './unsubscribe-api';
