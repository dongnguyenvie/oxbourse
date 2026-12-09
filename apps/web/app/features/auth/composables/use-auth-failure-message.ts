import type { Ref } from 'vue';
import type { ApiFailure } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { computed } from 'vue';

/** The translated text for a sign-in failure (`auth.errors.<CODE>`, ENG-97), or `null` when there is none. */
export function useAuthFailureMessage(failure: Ref<ApiFailure | null>) {
  const message = useErrorMessage('auth');
  return computed(() => message(failure.value));
}
