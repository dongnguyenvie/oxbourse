import { useTranslation } from 'react-i18next';
import { attempt, ok, usePending } from '@/core/api';
import { requestPhoneOtp as requestPhoneOtpRequest } from '@/core/api/__generated__/auth/auth';
import type { AuthResult } from '../errors';

/** ACC-152: `phone` is what the member typed, `country` the picked ISO code; `e164` is the number the API normalised. */
export function useRequestPhoneOtp() {
  const { i18n } = useTranslation();
  const { pending, track } = usePending();
  const requestPhoneOtp = (
    phone: string,
    country: string,
  ): Promise<AuthResult<{ challengeId: string; resendAvailableAt: string; e164: string }>> =>
    track(async () => {
      const locale = i18n.language === 'vi' ? 'vi' : 'en';
      const result = await attempt(() => requestPhoneOtpRequest({ phone, country, locale }));
      return result.ok ? ok({ ...result.value.challenge, e164: result.value.phone }) : result;
    });
  return { requestPhoneOtp, pending };
}
