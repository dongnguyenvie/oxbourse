import type { PermissionKey } from '@repo/core';
import { useAdminSessionStore } from '../session/admin-session-store';

/** `can(PermissionKey.USER_BAN)` for the signed-in admin. */
export function useAdminPermissions() {
  const store = useAdminSessionStore();
  const can = (permission: PermissionKey | null) =>
    permission === null || store.permissions.includes(permission);
  return { can };
}
