import * as Sentry from '@sentry/react-native';
import { appBuild, appRelease } from '@/core/app-info';
import { ENVIRONMENT, SENTRY_DSN } from '@/core/config';
import { scrub } from './scrub';

export const sentryEnabled = Boolean(SENTRY_DSN);

/** ENG-5: 10 % of traces in production, all elsewhere. */
const TRACES_SAMPLE_RATE = ENVIRONMENT === 'production' ? 0.1 : 1;

/** Call once at module load of the root layout. Does nothing without `EXPO_PUBLIC_SENTRY_DSN` (ENG-8). */
export function initSentry() {
  if (!SENTRY_DSN) return;
  Sentry.init({
    dsn: SENTRY_DSN,
    environment: ENVIRONMENT,
    release: appRelease,
    dist: appBuild ?? '0',
    sendDefaultPii: false,
    tracesSampleRate: TRACES_SAMPLE_RATE,
    // Session replay stays off (ENG-5): no mobileReplayIntegration, no sample rates.
    integrations: [Sentry.expoRouterIntegration()],
    beforeSend(event) {
      if (event.request) event.request = scrub(event.request);
      if (event.extra) event.extra = scrub(event.extra);
      if (event.contexts) event.contexts = scrub(event.contexts);
      // Keep the opaque member id only.
      if (event.user) event.user = event.user.id ? { id: event.user.id } : undefined;
      return event;
    },
    beforeBreadcrumb(breadcrumb) {
      return breadcrumb.data ? { ...breadcrumb, data: scrub(breadcrumb.data) } : breadcrumb;
    },
  });
}

/** User context is the member id only; null on sign-out. */
export function setSentryUser(memberId: string | null) {
  if (!sentryEnabled) return;
  Sentry.setUser(memberId ? { id: memberId } : null);
}

export const wrapWithSentry = <P extends Record<string, unknown>>(component: React.ComponentType<P>) =>
  sentryEnabled ? Sentry.wrap(component) : component;
