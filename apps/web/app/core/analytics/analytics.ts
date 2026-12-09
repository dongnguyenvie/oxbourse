import { AnalyticsEvent, type AnalyticsEventName, type AnalyticsEventProperties } from '@repo/core';
import * as Sentry from '@sentry/nuxt';
import posthog from 'posthog-js';
import { ADMIN_ROUTES_PREFIX } from '~/core/navigation/routes';

const CONSENT_KEY = 'hf_analytics_consent';

let enabled = false;

/** ENG-11: opted out until the member accepts; the choice survives reloads. */
function storedConsent(): boolean {
  try {
    return localStorage.getItem(CONSENT_KEY) === '1';
  } catch {
    // Storage blocked: no stored consent, so analytics stays off.
    return false;
  }
}

export function isAdminPath(path: string): boolean {
  return path === ADMIN_ROUTES_PREFIX || path.startsWith(`${ADMIN_ROUTES_PREFIX}/`);
}

/** Called once by plugins/posthog.client.ts; a no-op without a key (ENG-8 style). */
export function initAnalytics(options: { key: string; host: string; release: string; locale: () => string }) {
  if (!options.key || enabled) return;
  posthog.init(options.key, {
    api_host: options.host,
    autocapture: false,
    capture_pageview: false,
    capture_pageleave: false,
    disable_session_recording: true,
    persistence: 'localStorage+cookie',
    opt_out_capturing_by_default: !storedConsent(),
    // ENG-12: every event carries platform, app_version and locale.
    loaded: (instance) => {
      instance.register({ platform: 'web', app_version: options.release || 'dev' });
    },
    before_send: (event) => {
      if (!event) return null;
      if (isAdminPath(window.location.pathname)) return null;
      event.properties = { ...event.properties, locale: options.locale() };
      return event;
    },
  });
  enabled = true;
}

/** The stored choice, for the Settings switch (ENG-11). */
export function hasAnalyticsConsent(): boolean {
  return storedConsent();
}

/** Wired to the consent step and the Settings switch (ENG-11). */
export function setAnalyticsConsent(granted: boolean) {
  try {
    localStorage.setItem(CONSENT_KEY, granted ? '1' : '0');
  } catch {
    // Private mode: the choice then lasts for this page load only.
  }
  if (!enabled) return;
  if (granted) posthog.opt_in_capturing();
  else posthog.opt_out_capturing();
}

/** ENG-10: the opaque member id only. PostHog merges the anonymous id into it. */
export function identifyMember(userId: string) {
  Sentry.setUser({ id: userId });
  if (enabled) posthog.identify(userId);
}

export function resetMember() {
  Sentry.setUser(null);
  if (enabled) posthog.reset();
}

export function trackPageView(path: string) {
  if (!enabled || isAdminPath(path)) return;
  posthog.capture('$pageview', { $current_url: `${window.location.origin}${path}` });
}

/** Typed against the shared catalog; call sites never pass free text (ENG-10). */
export function track<E extends AnalyticsEventName & keyof AnalyticsEventProperties>(
  event: E,
  ...[properties]: AnalyticsEventProperties[E] extends Record<string, never>
    ? []
    : [AnalyticsEventProperties[E]]
) {
  if (!enabled || !import.meta.client || isAdminPath(window.location.pathname)) return;
  posthog.capture(event, properties);
}

export { AnalyticsEvent };
