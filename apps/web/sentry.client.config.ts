import * as Sentry from '@sentry/nuxt';
import {
  scrubBreadcrumb,
  scrubEvent,
  sentryEnvironment,
  tracesSampleRate,
} from '~/core/analytics/sentry-scrub';
import { useRuntimeConfig } from '#imports';

// ENG-8: no DSN, no Sentry.
const config = useRuntimeConfig().public;

if (config.sentryDsn) {
  const environment = sentryEnvironment(config.siteEnv);
  // ENG-4: sendDefaultPii stays at its default (false); beforeSend trims the rest.
  Sentry.init({
    dsn: config.sentryDsn,
    environment,
    release: config.sentryRelease || undefined,
    tracesSampleRate: tracesSampleRate(environment),
    // ENG-5: replay stays off.
    replaysSessionSampleRate: 0,
    replaysOnErrorSampleRate: 0,
    beforeSend: scrubEvent,
    beforeBreadcrumb: scrubBreadcrumb,
  });
}
