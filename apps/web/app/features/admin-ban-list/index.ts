/**
 * Public API of the `admin-ban-list` feature (R4, ENG-458): code outside `features/admin-ban-list/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { BAN_ENTRY_KINDS, emptyBanEntryForm } from './ban-entry-form';
export { useBanList } from './composables/use-ban-list';
export type { BanEntryRow } from './composables/use-ban-list';
