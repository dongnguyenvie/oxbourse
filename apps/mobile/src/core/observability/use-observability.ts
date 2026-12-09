import { AnalyticsEvent } from '@repo/core';
import { usePathname } from 'expo-router';
import { useEffect, useRef } from 'react';
import { useSessionState } from '@/core/session';
import { identifyMember, resetAnalytics, restoreAnalyticsConsent, track, trackScreen } from './analytics';
import { setSentryUser } from './sentry';

/** Mount once in the root layout: app_opened, member identity for both tools, and screen tracking. */
export function useObservability() {
  const pathname = usePathname();
  const { status, member } = useSessionState();
  const identified = useRef(false);
  const memberId = status === 'signedIn' ? (member?.id ?? null) : null;

  useEffect(() => {
    restoreAnalyticsConsent().then(() => track(AnalyticsEvent.APP_OPENED));
  }, []);

  useEffect(() => {
    // Wait out the cold-start `loading` state so a signed-in member is not reset before the snapshot loads.
    if (status === 'loading') return;
    if (memberId) {
      identifyMember(memberId);
      identified.current = true;
    } else if (identified.current) {
      // Sign-out only; a cold start while signed out keeps the anonymous id so sign-up merges into it.
      resetAnalytics();
      identified.current = false;
    }
    setSentryUser(memberId);
  }, [status, memberId]);

  useEffect(() => {
    trackScreen(pathname);
  }, [pathname]);
}
