import * as Sentry from '@sentry/nuxt';

/**
 * ENG-101: an unexpected failure the UI handled without the member's help
 * (a fallback took over). Sent to Sentry when it is set up (a no-op
 * otherwise) and logged in development, so it is never silently lost.
 */
export function reportError(error: unknown, context: string): void {
  if (import.meta.dev) console.warn(`[${context}]`, error);
  Sentry.captureException(error, { tags: { context } });
}

/**
 * ENG-101: `.catch(ignoreError('<reason>'))` for a rejection that is expected
 * and harmless; the reason documents why at the call site.
 */
export function ignoreError(_reason: string): () => undefined {
  return () => undefined;
}
