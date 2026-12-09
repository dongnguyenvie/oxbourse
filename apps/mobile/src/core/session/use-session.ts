import { useCallback } from 'react';
import { signOut as signOutRequest } from '@/core/api/__generated__/auth/auth';
import { sessionStore, type SessionPayload } from './session-store';
import { useSessionState } from './use-session-state';
import { reportError } from '@/core/observability/report-error';

type SignOutHook = () => Promise<void>;
const signOutHooks = new Set<SignOutHook>();

/** Work that still needs the session before sign-out revokes it (the push token, NTF-9). */
export function onBeforeSignOut(hook: SignOutHook) {
  signOutHooks.add(hook);
  return () => {
    signOutHooks.delete(hook);
  };
}

/** Session status and member snapshot for auth routing, plus sign-in / sign-out. */
export function useSession() {
  const { status, member, needsConsent } = useSessionState();
  const signIn = useCallback((payload: SessionPayload) => sessionStore.setTokens(payload), []);
  // ACC-37: revoke the session on the API first; local state is cleared even when that fails (offline).
  const signOut = useCallback(async () => {
    await Promise.all(
      [...signOutHooks].map((hook) => hook().catch((e) => reportError(e, 'session.signOutHook'))),
    );
    await signOutRequest().catch((e) => reportError(e, 'session.signOut'));
    await sessionStore.clear();
  }, []);
  return { status, member, needsConsent, signIn, signOut };
}
