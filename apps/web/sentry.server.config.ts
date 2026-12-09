import * as Sentry from '@sentry/nuxt';
import {
  scrubBreadcrumb,
  scrubEvent,
  sentryEnvironment,
  tracesSampleRate,
} from '~/core/analytics/sentry-scrub';

// Runs through `--import` before Nuxt boots, so it reads the environment
// directly. ENG-8: no DSN, no Sentry.
const dsn = process.env.NUXT_PUBLIC_SENTRY_DSN;

if (dsn) {
  const environment = sentryEnvironment(process.env.NUXT_PUBLIC_SITE_ENV ?? 'development');
  // ENG-4: sendDefaultPii stays at its default (false); beforeSend trims the rest.
  Sentry.init({
    dsn,
    environment,
    release: process.env.NUXT_PUBLIC_SENTRY_RELEASE || undefined,
    tracesSampleRate: tracesSampleRate(environment),
    beforeSend: scrubEvent,
    beforeBreadcrumb: scrubBreadcrumb,
  });
}
