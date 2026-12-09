import { attempt, ok, usePending } from '@/core/api';
import { acceptConsent as acceptConsentRequest } from '@/core/api/__generated__/auth/auth';
import { sessionStore } from '@/core/session';
import type { AuthResult } from '../errors';
import { useCurrentConsent } from './use-current-consent';

export function useAcceptConsent() {
  const fetchConsent = useCurrentConsent();
  const { pending, track } = usePending();
  const acceptConsent = (): Promise<AuthResult> =>
    track(async () => {
      const consent = await fetchConsent();
      const result = await attempt(() => acceptConsentRequest(consent));
      if (!result.ok) return result;
      await sessionStore.updateMember({ needsConsent: false });
      return ok();
    });
  return { acceptConsent, pending };
}
