import * as Sentry from '@sentry/react-native';
import { sentryEnabled } from './sentry';

/**
 * An unexpected failure the caller recovers from (ENG-101): sent to Sentry when it is
 * enabled (scrubbed by `beforeSend`), logged in development. `context` names the area.
 */
export function reportError(error: unknown, context: string | Record<string, unknown>) {
  const extra = typeof context === 'string' ? { area: context } : context;
  if (__DEV__) console.warn('[reportError]', extra, error);
  if (!sentryEnabled) return;
  Sentry.captureException(error, {
    tags: typeof context === 'string' ? { area: context } : undefined,
    extra,
  });
}

/**
 * Catch handler for a failure that is expected and harmless (ENG-101). `reason` says why
 * it may fail; it is only documentation and never reported.
 */
export function ignoreError(reason: string): (error: unknown) => undefined {
  void reason;
  return () => undefined;
}
