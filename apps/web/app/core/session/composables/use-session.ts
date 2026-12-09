import { storeToRefs } from 'pinia';
import { signIn, signOut } from '../session';
import { useSessionStore } from '../session-store';
import { computed } from 'vue';

/**
 * Member session for pages and route middleware. `status` is `loading` only
 * until the api plugin has tried to restore the session on page load,
 * which it awaits — so middleware already sees `signedIn` or `signedOut`.
 */
export function useSession() {
  const store = useSessionStore();
  const { status, userId, memberStatus, isNewUser, needsConsent } = storeToRefs(store);

  return {
    status,
    userId,
    memberStatus,
    isNewUser,
    needsConsent,
    isSignedIn: computed(() => status.value === 'signedIn'),
    signIn,
    signOut,
  };
}
