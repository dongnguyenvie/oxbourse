import type { AuthPayload } from '@/core/api';
import { useSession } from '@/core/session';

/** Stores the new session; the root layout then routes on `user.status` / `needsConsent`. */
export function useCompleteSignIn() {
  const { signIn } = useSession();
  return (payload: AuthPayload) => signIn(payload);
}
