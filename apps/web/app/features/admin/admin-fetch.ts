import { ErrorCode } from '@repo/core';
import { ROUTES } from '~/core/navigation/routes';
import { getAdminAccessToken, refreshAdminSession } from './session/admin-session';
import { useAdminSessionStore } from './session/admin-session-store';
import { requestApi, type RequestAuth } from '~/core/api/client';
import { navigateTo } from '#imports';

/**
 * The fetch wrapper of the admin service layer (mutator of the `admin` output in `orval.config.ts`):
 * same as `apiFetch`, but signed with the admin session's own token, never the member's (ADM-1).
 * A rejected refresh signs the admin out (see admin-session.ts).
 */

/** ADM-20: the API holds this admin until the password is changed; the guard keeps them on the account page. */
function holdForPasswordChange() {
  const store = useAdminSessionStore();
  if (!store.admin || store.admin.mustChangePassword) return;
  store.setAdmin({ ...store.admin, mustChangePassword: true });
  void navigateTo(ROUTES.admin.account);
}

const adminAuth: RequestAuth = {
  getToken: getAdminAccessToken,
  refresh: refreshAdminSession,
  currentToken: () => useAdminSessionStore().accessToken,
  onFailure: (code) => {
    if (code === ErrorCode.PASSWORD_CHANGE_REQUIRED) holdForPasswordChange();
  },
};

export async function adminFetch<T>(path: string, init: RequestInit = {}): Promise<T> {
  return requestApi<T>(path, init, adminAuth);
}

export default adminFetch;
