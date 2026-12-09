import { useTranslation } from 'react-i18next';
import { attempt, ok, usePending } from '@/core/api';
import { submitBanAppeal as submitBanAppealRequest } from '@/core/api/__generated__/moderation/moderation';
import type { AuthResult } from '../errors';

/** MOD-82: appeal with the token from the refused sign-in; no session. */
export function useSubmitBanAppeal() {
  const { i18n } = useTranslation();
  const { pending, track } = usePending();
  const submitBanAppeal = (appealToken: string, message: string): Promise<AuthResult> =>
    track(async () => {
      const locale = i18n.language === 'vi' ? 'vi' : 'en';
      const result = await attempt(() => submitBanAppealRequest({ appealToken, message, locale }));
      return result.ok ? ok() : result;
    });
  return { submitBanAppeal, pending };
}
