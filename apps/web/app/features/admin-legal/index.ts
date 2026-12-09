/**
 * Public API of the `admin-legal` feature (R4, ENG-458): code outside `features/admin-legal/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { default as AdminLegalMarkdownEditor } from './components/markdown-editor.vue';
export { useLegalDocuments } from './composables/use-legal-documents';
export { LEGAL_LOCALES, LEGAL_TYPES, RECONSENT_TYPES } from './legal-options';
