import { attempt, fail, ok, usePending } from '@/core/api';
import { verifyEmailOtp as verifyEmailOtpRequest } from '@/core/api/__generated__/auth/auth';
import { deviceInput } from '../device-input';
import type { AuthResult } from '../errors';
import { useCompleteSignIn } from './use-complete-sign-in';
import { useCurrentConsent } from './use-current-consent';
import { useOpenRestore } from './use-open-restore';

export function useVerifyEmailOtp() {
  const { pending, track } = usePending();
  const complete = useCompleteSignIn();
  const openRestore = useOpenRestore();
  const fetchConsent = useCurrentConsent();
  const verifyEmailOtp = (challengeId: string, code: string): Promise<AuthResult> =>
    track(async () => {
      // Consent is always sent: the code is burned before the API knows the account is new (ACC-25).
      const consent = await fetchConsent();
      const result = await attempt(() =>
        verifyEmailOtpRequest({ challengeId, code, consent, device: deviceInput() }),
      );
      if (!result.ok) {
        openRestore(result.error);
        return fail(result.error);
      }
      await complete(result.value.session);
      return ok();
    });
  return { verifyEmailOtp, pending };
}
