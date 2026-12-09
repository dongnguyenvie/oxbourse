import { OnboardingStep } from '@repo/core';

/** ACC-180: the steps in the order the API checks them; the name is the only one. */
export const ONBOARDING_STEPS = [OnboardingStep.NAME] as const;

export type OnboardingStepKey = (typeof ONBOARDING_STEPS)[number];
