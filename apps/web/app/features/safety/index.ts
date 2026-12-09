/**
 * Public API of the `safety` feature (R4, ENG-458): code outside `features/safety/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { default as SafetyActionsMenu } from './components/actions-menu.vue';
export { default as SafetyHost } from './components/host.vue';
export { default as SafetyModerationNotice } from './components/moderation-notice.vue';
export { useSafety } from './composables/use-safety';
