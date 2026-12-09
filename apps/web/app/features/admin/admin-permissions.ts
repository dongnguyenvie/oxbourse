import type { PermissionKey } from '@repo/core';
import { ADMIN_NAV, ROUTES } from '~/core/navigation/routes';

/**
 * Per-screen permissions (admin.md Screens). The screen's permission is the
 * one on its ADMIN_NAV entry; sub-routes (`/admin/users/:id`) inherit their
 * section's. The UI only hides; the API checks every call (ADM-2, ADM-7).
 */
export function screenPermission(path: string): PermissionKey | null {
  const entry = ADMIN_NAV.find(
    (item) => item.to !== ROUTES.admin.dashboard && (path === item.to || path.startsWith(`${item.to}/`)),
  );
  return entry?.permission ?? null;
}
