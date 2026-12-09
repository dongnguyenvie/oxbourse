import { APP_ROUTES_PREFIX, ROUTES } from '~/core/navigation/routes';
import type { ClientSession } from '~/core/session/session-types';

/** Member status of an account that has not finished onboarding (API `MemberStatus`). */
export const ONBOARDING_STATUS = 'ONBOARDING';

/**
 * The `redirect` query a guard put on /sign-in (WEB-14). Only paths inside the
 * member app are honoured, so a crafted link cannot bounce the member off-site
 * or into the admin console.
 */
export function safeRedirect(value: unknown): string | null {
  const path = Array.isArray(value) ? value[0] : value;
  if (typeof path !== 'string') return null;
  if (!path.startsWith(`${APP_ROUTES_PREFIX}/`) && path !== APP_ROUTES_PREFIX) return null;
  if (path.startsWith('//') || path.includes('\\')) return null;
  return path;
}

type SessionState = Pick<ClientSession, 'memberStatus' | 'needsConsent'>;

/**
 * Where a signed-in member goes next: consent first (ACC-27), then onboarding,
 * then the page they asked for, else Home.
 */
export function nextMemberRoute(session: SessionState, redirect: string | null) {
  const query = redirect ? { redirect } : undefined;
  if (session.needsConsent) return { path: ROUTES.auth.consent, query };
  if (session.memberStatus === ONBOARDING_STATUS) return { path: ROUTES.onboarding.home, query };
  return { path: redirect ?? ROUTES.app.home };
}
