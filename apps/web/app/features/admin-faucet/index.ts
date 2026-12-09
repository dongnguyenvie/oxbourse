/**
 * Public API of the "admin-faucet" feature (R4, ENG-458): the only entry point for code outside
 * this folder. Import from '~/features/admin-faucet', never from a file inside it.
 */
export { useAdminFaucet } from './composables/use-admin-faucet';
export type { AdminFaucetAssetRow, AdminFaucetStats } from './admin-faucet-types';
