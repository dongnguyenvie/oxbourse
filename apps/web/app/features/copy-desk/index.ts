/**
 * Public API of the "copy-desk" feature (R4, ENG-458): the follow dialog, my copies and the lead
 * dashboard (XUI-19..XUI-21). Import from '~/features/copy-desk', never from a file inside it.
 */
export { default as FollowDialog } from './components/follow-dialog.vue';
export { default as LeadDeskPanel } from './components/lead-desk-panel.vue';
export { default as MyCopiesPanel } from './components/my-copies-panel.vue';
export { useLeadDesk } from './composables/use-lead-desk';
export { useMyCopies } from './composables/use-my-copies';
