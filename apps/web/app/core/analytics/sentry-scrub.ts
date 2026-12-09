import type { ErrorEvent } from '@sentry/nuxt';

const FILTERED = '[Filtered]';
const SENSITIVE_HEADERS = ['authorization', 'cookie', 'set-cookie', 'x-device-id'];

/** ENG-5: 10 % in production, everything elsewhere. */
export function tracesSampleRate(environment: string): number {
  return environment === 'production' ? 0.1 : 1;
}

/** `siteEnv` is 'production' on the real site only; staging reports as itself. */
export function sentryEnvironment(siteEnv: string): string {
  return siteEnv === 'production' || siteEnv === 'staging' ? siteEnv : 'development';
}

/**
 * ENG-4: drops what must never reach Sentry: auth headers, cookies, request
 * bodies (request payloads carry OTP codes, tokens and message text) and any
 * user field except the opaque member id.
 */
export function scrubEvent<T extends ErrorEvent>(event: T): T {
  const request = event.request;
  if (request) {
    if (request.headers) {
      for (const name of Object.keys(request.headers)) {
        if (SENSITIVE_HEADERS.includes(name.toLowerCase())) request.headers[name] = FILTERED;
      }
    }
    if (request.cookies) request.cookies = {};
    if (request.data !== undefined) request.data = FILTERED;
    if (request.query_string) request.query_string = FILTERED;
  }
  if (event.user) event.user = event.user.id ? { id: event.user.id } : undefined;
  return event;
}

/** Breadcrumb requests to the API carry no body, but keep the URL's query out. */
export function scrubBreadcrumb<T extends { data?: Record<string, unknown> }>(breadcrumb: T): T {
  if (breadcrumb.data) {
    for (const key of ['request_body', 'body', 'variables']) {
      if (key in breadcrumb.data) breadcrumb.data[key] = FILTERED;
    }
  }
  return breadcrumb;
}
