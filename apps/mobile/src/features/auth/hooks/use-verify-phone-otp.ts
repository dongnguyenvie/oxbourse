import { attempt, fail, ok, usePending } from '@/core/api';
import { verifyPhoneOtp as verifyPhoneOtpRequest } from '@/core/api/__generated__/auth/auth';
import { deviceInput } from '../device-input';
import type { AuthResult } from '../errors';
import { useCompleteSignIn } from './use-complete-sign-in';
import { useCurrentConsent } from './use-current-consent';
import { useOpenRestore } from './use-open-restore';

export function useVerifyPhoneOtp() {
  const { pending, track } = usePending();
  const complete = useCompleteSignIn();
  const openRestore = useOpenRestore();
  const fetchConsent = useCurrentConsent();
  const verifyPhoneOtp = (challengeId: string, code: string): Promise<AuthResult> =>
    track(async () => {
      const consent = await fetchConsent();
      const result = await attempt(() =>
        verifyPhoneOtpRequest({ challengeId, code, consent, device: deviceInput() }),
      );
      if (!result.ok) {
        openRestore(result.error);
        return fail(result.error);
      }
      await complete(result.value.session);
      return ok();
    });
  return { verifyPhoneOtp, pending };
}
