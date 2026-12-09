import { MemberStatus } from '@repo/core';
import { useSessionState } from '@/core/session';

export type AuthRoute = 'loading' | 'auth' | 'consent' | 'onboarding' | 'tabs';

/** Where the member belongs: signed out → auth, stale consent → consent, ONBOARDING → onboarding, else tabs. */
export function useAuthRoute(): AuthRoute {
  const { status, member, needsConsent } = useSessionState();
  if (status === 'loading') return 'loading';
  if (status === 'signedOut') return 'auth';
  if (needsConsent) return 'consent';
  if (member?.status === MemberStatus.ONBOARDING) return 'onboarding';
  return 'tabs';
}
