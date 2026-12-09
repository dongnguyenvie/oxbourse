import { OnboardingStep } from '@repo/core';
import {
  completeOnboarding,
  me as fetchMe,
  updateOnboarding,
} from '~/core/api/__generated__/member/users/users';
import type { MyAccount, UpdateOnboardingRequest } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { useSessionStore } from '~/core/session/session-store';
import { ONBOARDING_STEPS, type OnboardingStepKey } from '../onboarding-steps';
import { computed, ref } from 'vue';

/**
 * Onboarding state for the web wizard (ACC-180): the first name is saved and the
 * wizard finishes by completing onboarding. Each action resolves its failure,
 * `null` once saved (ENG-302).
 */
export function useOnboarding() {
  const store = useSessionStore();
  const me = ref<MyAccount | null>(null);
  const step = ref<OnboardingStepKey>(OnboardingStep.NAME);
  const failure = ref<ApiFailure | null>(null);
  /** Set once completeOnboarding succeeded; the page then leaves for the app. */
  const done = ref(false);

  const saving = ref(false);
  const loading = ref(false);
  const index = computed(() => ONBOARDING_STEPS.indexOf(step.value));

  async function start(): Promise<ApiFailure | null> {
    failure.value = null;
    loading.value = true;
    let loaded: MyAccount;
    try {
      loaded = (await fetchMe()).me;
    } catch (error) {
      failure.value = errorFailure(error);
      return failure.value;
    } finally {
      loading.value = false;
    }
    me.value = loaded;
    if (loaded.onboarding.completed || loaded.onboarding.nextStep === OnboardingStep.DONE) return finish();
    return null;
  }

  /** Saves the name, then completes onboarding. */
  async function saveBasics(input: UpdateOnboardingRequest): Promise<ApiFailure | null> {
    failure.value = null;
    saving.value = true;
    try {
      me.value = (await updateOnboarding(input)).me;
    } catch (error) {
      failure.value = errorFailure(error);
      return failure.value;
    } finally {
      saving.value = false;
    }
    return finish();
  }

  /** ACC-180: status becomes ACTIVE; the session store follows so the route guard lets /app through. */
  async function finish(): Promise<ApiFailure | null> {
    failure.value = null;
    saving.value = true;
    let completed: MyAccount;
    try {
      completed = (await completeOnboarding()).me;
    } catch (error) {
      failure.value = errorFailure(error);
      return failure.value;
    } finally {
      saving.value = false;
    }
    me.value = completed;
    store.$patch({ memberStatus: completed.status });
    done.value = true;
    return null;
  }

  return { me, step, index, failure, saving, loading, done, start, saveBasics };
}

export type OnboardingState = ReturnType<typeof useOnboarding>;
