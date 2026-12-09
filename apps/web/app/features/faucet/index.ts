/**
 * Public API of the "faucet" feature (R4, ENG-458): the only entry point for code outside
 * this folder. Import from '~/features/faucet', never from a file inside it.
 */
export { default as FaucetBanner } from './components/faucet-banner.vue';
export { default as FaucetTopupDialog } from './components/faucet-topup-dialog.vue';
export { useFaucetStore } from './faucet-store';
