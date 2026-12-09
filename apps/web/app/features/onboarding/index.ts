/**
 * Public API of the `onboarding` feature (R4, ENG-458): code outside `features/onboarding/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { default as OnboardingNameStep } from './components/name-step.vue';
export { useOnboarding } from './composables/use-onboarding';
export type { OnboardingState } from './composables/use-onboarding';
export { ONBOARDING_STEPS } from './onboarding-steps';
