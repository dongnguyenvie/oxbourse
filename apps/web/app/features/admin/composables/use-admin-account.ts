import { adminChangePassword, adminMe } from '~/core/api/__generated__/admin/admin-auth/admin-auth';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall } from '../admin-client';
import { useAdminSessionStore } from '../session/admin-session-store';

/** The signed-in admin's own account (ADM-15). */
export function useAdminAccount() {
  const store = useAdminSessionStore();

  /**
   * Changes the password, then refreshes the admin in the session store so a
   * forced change (`mustChangePassword`) is lifted; if that reload fails the
   * flag is cleared locally.
   */
  async function changePassword(currentPassword: string, newPassword: string): Promise<ApiFailure | null> {
    const result = await adminCall(() => adminChangePassword({ currentPassword, newPassword }));
    if (result.failure) return result.failure;
    const me = await adminCall(() => adminMe());
    if (!me.failure) store.setAdmin({ ...me.data.admin, permissions: me.data.admin.permissions ?? [] });
    else if (store.admin) store.setAdmin({ ...store.admin, mustChangePassword: false });
    return null;
  }

  return { changePassword };
}
