/**
 * Public API of the `support` feature (R4, ENG-458): code outside `features/support/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { default as SupportRequestForm } from './components/request-form.vue';
