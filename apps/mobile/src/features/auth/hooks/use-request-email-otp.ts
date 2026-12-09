import { useTranslation } from 'react-i18next';
import { attempt, ok, usePending } from '@/core/api';
import { requestEmailOtp as requestEmailOtpRequest } from '@/core/api/__generated__/auth/auth';
import type { AuthResult } from '../errors';

export function useRequestEmailOtp() {
  const { i18n } = useTranslation();
  const { pending, track } = usePending();
  const requestEmailOtp = (
    email: string,
  ): Promise<AuthResult<{ challengeId: string; resendAvailableAt: string }>> =>
    track(async () => {
      const locale = i18n.language === 'vi' ? 'vi' : 'en';
      const result = await attempt(() => requestEmailOtpRequest({ email, locale }));
      return result.ok ? ok(result.value.challenge) : result;
    });
  return { requestEmailOtp, pending };
}
