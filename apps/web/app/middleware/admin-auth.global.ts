import { ADMIN_ROUTES_PREFIX, ROUTES } from '~/core/navigation/routes';
import {
  screenPermission,
  restoreAdminSession,
  setAdminSessionExpiredHandler,
  useAdminSessionStore,
} from '~/features/admin';
import { defineNuxtRouteMiddleware, navigateTo, useRouter } from '#imports';

/**
 * Admin console guard. Member routes are handled by member-auth.global.ts;
 * the admin session is separate (ADM-1) and restored here from its own cookie
 * on the first /admin navigation.
 *
 * - `/admin/sign-in` with a session → `/admin`.
 * - Any other `/admin/*` without a session → `/admin/sign-in?redirect=<path>`.
 * - An invited admin with `mustChangePassword` → `/admin/account` first.
 * - A screen whose permission the role lacks (admin.md Screens) → `/admin`.
 */
export default defineNuxtRouteMiddleware(async (to) => {
  if (!to.path.startsWith(ADMIN_ROUTES_PREFIX)) return;

  setAdminSessionExpiredHandler(() => {
    const router = useRouter();
    void router.push({ path: ROUTES.admin.signIn, query: { redirect: router.currentRoute.value.fullPath } });
  });
  await restoreAdminSession();
  const store = useAdminSessionStore();

  if (to.path === ROUTES.admin.signIn) {
    return store.status === 'signedIn' ? navigateTo(ROUTES.admin.dashboard) : undefined;
  }
  if (store.status !== 'signedIn' || !store.admin) {
    return navigateTo({ path: ROUTES.admin.signIn, query: { redirect: to.fullPath } });
  }
  if (store.admin.mustChangePassword && to.path !== ROUTES.admin.account) {
    return navigateTo(ROUTES.admin.account);
  }

  const permission = screenPermission(to.path);
  if (permission && !store.permissions.includes(permission)) return navigateTo(ROUTES.admin.dashboard);
});
