import { APP_ROUTES_PREFIX, ROUTES } from '~/core/navigation/routes';
import { fetchMaintenance } from '~/features/marketing';
import { defineNuxtRouteMiddleware, navigateTo } from '#imports';

/**
 * While the API is in maintenance mode the member app area shows the
 * maintenance page; public pages and the admin console stay up (APP-25).
 * Runs on client navigations only — `/app/**` is not server-rendered.
 */
export default defineNuxtRouteMiddleware(async (to) => {
  if (import.meta.server) return;
  if (to.path !== APP_ROUTES_PREFIX && !to.path.startsWith(`${APP_ROUTES_PREFIX}/`)) return;

  if (await fetchMaintenance())
    return navigateTo({ path: ROUTES.public.maintenance, query: { from: to.fullPath } });
});
