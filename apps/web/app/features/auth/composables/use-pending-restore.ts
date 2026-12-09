import { storeToRefs } from 'pinia';
import { useAuthStore } from '../auth-store';

/** In memory only (`auth` store): the token is single-use and short-lived, so it never goes into the URL or storage. */
export function usePendingRestore() {
  return storeToRefs(useAuthStore()).pendingRestore;
}
