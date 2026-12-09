/**
 * Public API of the `admin-support` feature (R4, ENG-458): code outside `features/admin-support/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { default as AdminSupportRequestSheet } from './components/request-sheet.vue';
export { useSupportRequests } from './composables/use-support-requests';
export type { SupportRequestRow } from './composables/use-support-requests';
