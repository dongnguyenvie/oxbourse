/**
 * Public API of the "members" feature (R4, ENG-458): the only entry point for code outside
 * this folder. Import from '~/features/members', never from a file inside it. Add an export when
 * another feature, a view or a layout needs it.
 *
 * Do not re-export side-effect, heavy or server-only files (plugins, ag-grid
 * registration, anything that touches `process.server`): import those by path
 * where they are needed, so the barrel stays cheap and cycle-free.
 */
export { default as MembersList } from './components/members-list.vue';
export type { MemberItem } from './members-types';
