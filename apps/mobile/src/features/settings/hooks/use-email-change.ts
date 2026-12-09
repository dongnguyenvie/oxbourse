import { Locale } from '@repo/core';
import { attempt, ok, usePending, type Result } from '@/core/api';
import { confirmEmailChange, requestEmailChange } from '@/core/api/__generated__/users/users';
import { useReloadAccount } from './use-reload-account';

/** ACC-47, ACC-101: OTP to the new address, then the code replaces (or adds) the email identity. */
export function useEmailChange() {
  const { pending, track } = usePending();
  const reloadAccount = useReloadAccount();

  const request = (newEmail: string, locale: Locale): Promise<Result<{ resendAvailableAt: string }>> =>
    track(async () => {
      const result = await attempt(() =>
        requestEmailChange({ newEmail, locale: locale === Locale.VI ? 'vi' : 'en' }),
      );
      return result.ok ? ok({ resendAvailableAt: result.value.request.resendAvailableAt }) : result;
    });

  const confirm = (code: string): Promise<Result> =>
    track(async () => {
      const result = await attempt(() => confirmEmailChange({ code }));
      if (!result.ok) return result;
      await reloadAccount();
      return ok();
    });

  return { request, confirm, pending };
}
