import { acceptConsent } from '~/core/api/__generated__/member/auth/auth';
import { reportError } from '~/core/analytics/report-error';
import { apiFailure, errorFailure, ApiError, WebErrorCode, type ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';
import { useCurrentConsent } from './use-current-consent';

/** ACC-27: accepts the current Terms / Privacy versions, fetched fresh just before. */
export function useAcceptConsent() {
  const consent = useCurrentConsent();
  const pending = ref(false);

  async function accept(): Promise<ApiFailure | null> {
    pending.value = true;
    try {
      await acceptConsent(await consent.get());
      return null;
    } catch (error) {
      if (error instanceof ApiError) return errorFailure(error);
      reportError(error, 'auth.consent');
      return apiFailure(WebErrorCode.UNKNOWN);
    } finally {
      pending.value = false;
    }
  }

  return { pending, accept };
}
