import { ref } from 'vue';
import { requestStepUpOtp, verifyStepUpOtp } from '~/core/api/__generated__/member/auth/auth';
import type { RequestStepUpOtpRequestLocale } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';

/**
 * SEC-9 / XUI-6: the email one-time code a money-moving action needs. `request()` emails a code
 * and keeps its challenge id; `verify()` opens a five-minute window (`expiresAt`), after which
 * the withdrawal can be sent. Both return the failure instead of throwing (ENG-300).
 */
export function useStepUp() {
  const challengeId = ref<string | null>(null);
  const resendAt = ref<string | null>(null);
  const expiresAt = ref<string | null>(null);
  const pending = ref(false);
  const failure = ref<ApiFailure | null>(null);

  function reset() {
    challengeId.value = null;
    resendAt.value = null;
    expiresAt.value = null;
    failure.value = null;
  }

  /** True while the verified window is still open. */
  function fresh(): boolean {
    return !!expiresAt.value && new Date(expiresAt.value).getTime() > Date.now();
  }

  async function request(locale: RequestStepUpOtpRequestLocale): Promise<boolean> {
    pending.value = true;
    failure.value = null;
    try {
      const { challenge } = await requestStepUpOtp({ locale });
      challengeId.value = challenge.challengeId;
      resendAt.value = challenge.resendAvailableAt;
      return true;
    } catch (e) {
      failure.value = errorFailure(e);
      return false;
    } finally {
      pending.value = false;
    }
  }

  async function verify(code: string): Promise<boolean> {
    if (!challengeId.value) return false;
    pending.value = true;
    failure.value = null;
    try {
      const out = await verifyStepUpOtp({ challengeId: challengeId.value, code });
      expiresAt.value = out.stepUpExpiresAt;
      return true;
    } catch (e) {
      failure.value = errorFailure(e);
      return false;
    } finally {
      pending.value = false;
    }
  }

  return { challengeId, resendAt, expiresAt, pending, failure, reset, fresh, request, verify };
}
