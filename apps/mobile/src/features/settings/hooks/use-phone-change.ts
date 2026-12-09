import { Locale } from '@repo/core';
import { attempt, ok, usePending, type Result } from '@/core/api';
import { confirmPhoneChange, requestPhoneChange } from '@/core/api/__generated__/users/users';
import { useReloadAccount } from './use-reload-account';

/** ACC-157, ACC-158: OTP to the new number, then the code adds (or replaces) the phone identity. */
export function usePhoneChange() {
  const { pending, track } = usePending();
  const reloadAccount = useReloadAccount();

  const request = (
    newPhone: string,
    country: string,
    locale: Locale,
  ): Promise<Result<{ resendAvailableAt: string }>> =>
    track(async () => {
      const result = await attempt(() =>
        requestPhoneChange({ newPhone, country, locale: locale === Locale.VI ? 'vi' : 'en' }),
      );
      return result.ok ? ok({ resendAvailableAt: result.value.request.resendAvailableAt }) : result;
    });

  const confirm = (code: string): Promise<Result> =>
    track(async () => {
      const result = await attempt(() => confirmPhoneChange({ code }));
      if (!result.ok) return result;
      await reloadAccount();
      return ok();
    });

  return { request, confirm, pending };
}
