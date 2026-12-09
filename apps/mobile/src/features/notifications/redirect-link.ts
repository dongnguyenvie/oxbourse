import { MemberStatus } from '@repo/core';
import { sessionStore } from '@/core/session';
import { hrefToPath, linkToRoute } from '@/core/navigation/links';
import { reportError } from '@/core/observability';
import { setPendingLink } from './pending-link-store';

/** Same rule as `useAuthRoute`: only a signed-in, consented, onboarded member can open a target. */
async function canOpenLinkNow() {
  await sessionStore.bootstrap();
  const { status, member, needsConsent } = sessionStore.get();
  return status === 'signedIn' && !needsConsent && member?.status !== MemberStatus.ONBOARDING;
}

/**
 * Expo Router system-path hook (`app/+native-intent.tsx`): rewrites our links to app routes;
 * before sign-in the target is kept and the app opens at its start (`/`), which routes to sign-in.
 */
export async function redirectLink(path: string): Promise<string> {
  const target = linkToRoute(path);
  if (!target) return path;
  if (
    await canOpenLinkNow().catch((e) => {
      reportError(e, 'notifications.link');
      return false;
    })
  )
    return hrefToPath(target);
  setPendingLink(target);
  return '/';
}
