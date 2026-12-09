/**
 * Public API of the `auth` feature (R4, ENG-458): code outside `features/auth/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { ONBOARDING_STATUS, nextMemberRoute, safeRedirect } from './auth-redirect';
export type { CodeChallenge } from './auth-types';
export { default as AuthCard } from './components/auth-card.vue';
export { default as AuthCodeStep } from './components/code-step.vue';
export { default as AuthEmailStep } from './components/email-step.vue';
export { default as AuthLegalNote } from './components/legal-note.vue';
export { default as AuthPhoneField } from './components/phone-field.vue';
export { default as AuthPhoneStep } from './components/phone-step.vue';
export { default as AuthProviderButtons } from './components/provider-buttons.vue';
export { useAcceptConsent } from './composables/use-accept-consent';
export { useAuthFailureMessage } from './composables/use-auth-failure-message';
export { useBanAppeal } from './composables/use-ban-appeal';
export { usePendingAppeal } from './composables/use-pending-appeal';
export { usePendingRestore } from './composables/use-pending-restore';
export { useSocialProviders } from './composables/use-social-providers';
