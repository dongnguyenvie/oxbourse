import { APP_ROUTES_PREFIX, ONBOARDING_ROUTES_PREFIX, ROUTES } from '~/core/navigation/routes';
import { nextMemberRoute, ONBOARDING_STATUS, safeRedirect } from '~/features/auth';
import { useSessionStore } from '~/core/session/session-store';
import { defineNuxtRouteMiddleware, navigateTo } from '#imports';

/**
 * Member routing (WEB-14, ACC-123). The api plugin has already restored
 * the session, so the status here is settled.
 *
 * - `/app/**` needs a signed-in member who accepted the current consent and
 *   finished onboarding; a signed-out visitor goes to `/sign-in` and comes
 *   back afterwards.
 * - `/sign-in/consent` and `/onboarding` need a session, and are only for
 *   members who still have that step to do.
 * - `/sign-in` with a session goes on to wherever the member belongs.
 *
 * These routes have no `/vi/` variant (WEB-12i), so matching the unprefixed
 * path covers them.
 *
 * Admin routes are left to auth.global.ts.
 */
export default defineNuxtRouteMiddleware((to) => {
  const isApp = to.path === APP_ROUTES_PREFIX || to.path.startsWith(`${APP_ROUTES_PREFIX}/`);
  const isOnboarding =
    to.path === ONBOARDING_ROUTES_PREFIX || to.path.startsWith(`${ONBOARDING_ROUTES_PREFIX}/`);
  const isConsent = to.path === ROUTES.auth.consent;
  const isSignIn = to.path === ROUTES.auth.signIn;
  if (!isApp && !isOnboarding && !isConsent && !isSignIn) return;

  const session = useSessionStore();
  const redirect = isApp ? to.fullPath : safeRedirect(to.query.redirect);

  if (session.status !== 'signedIn') {
    if (isSignIn) return;
    return navigateTo(
      { path: ROUTES.auth.signIn, query: redirect ? { redirect } : undefined },
      { replace: true },
    );
  }

  const target = nextMemberRoute(
    { memberStatus: session.memberStatus ?? '', needsConsent: session.needsConsent },
    isApp ? null : redirect,
  );

  if (isSignIn) return navigateTo(target, { replace: true });
  if (session.needsConsent) {
    if (isConsent) return;
    return navigateTo(
      { path: ROUTES.auth.consent, query: redirect ? { redirect } : undefined },
      { replace: true },
    );
  }
  const onboarding = session.memberStatus === ONBOARDING_STATUS;
  if (isConsent || (isOnboarding && !onboarding)) return navigateTo(target, { replace: true });
  if (isApp && onboarding) {
    return navigateTo({ path: ROUTES.onboarding.home, query: { redirect: to.fullPath } }, { replace: true });
  }
});
