import AsyncStorage from '@react-native-async-storage/async-storage';
import { AnalyticsEvent, type AnalyticsEventName, type AnalyticsEventProperties } from '@repo/core';
import i18n from 'i18next';
import PostHog from 'posthog-react-native';
import { appVersion, platform } from '@/core/app-info';
import { ENVIRONMENT, POSTHOG_HOST, POSTHOG_KEY } from '@/core/config';
import { ignoreError } from './report-error';
import { storageKey } from '@/core/brand';

/** ENG-11: analytics is off until the member accepts "Help improve the app"; the choice is kept on device. */
const CONSENT_KEY = storageKey('analyticsConsent');

const client = POSTHOG_KEY
  ? new PostHog(POSTHOG_KEY, {
      host: POSTHOG_HOST,
      defaultOptIn: false,
      captureAppLifecycleEvents: false,
      enableSessionReplay: false,
    })
  : null;

/** Applies the saved consent choice; call once at app start. */
export async function restoreAnalyticsConsent() {
  if (!client) return;
  const saved = await AsyncStorage.getItem(CONSENT_KEY).catch(
    ignoreError('storage unavailable: consent reads as not given'),
  );
  if (saved === 'true') await client.optIn();
  else await client.optOut();
}

/** The saved choice; false until the member opts in. */
export async function getAnalyticsConsent(): Promise<boolean> {
  const saved = await AsyncStorage.getItem(CONSENT_KEY).catch(
    ignoreError('storage unavailable: consent reads as not given'),
  );
  return saved === 'true';
}

/** Onboarding consent step and the Settings switch both call this. */
export async function setAnalyticsConsent(granted: boolean) {
  await AsyncStorage.setItem(CONSENT_KEY, String(granted)).catch(
    ignoreError('storage unavailable: asked again next start'),
  );
  if (!client) return;
  if (granted) await client.optIn();
  else await client.optOut();
}

/** ENG-12: every event carries platform, app_version and locale. */
const common = () => ({
  platform: platform.toLowerCase(),
  app_version: appVersion,
  locale: i18n.language,
  environment: ENVIRONMENT,
});

export function track<E extends AnalyticsEventName>(
  event: E,
  ...[properties]: AnalyticsEventProperties[E] extends Record<string, never>
    ? []
    : [AnalyticsEventProperties[E]]
) {
  client?.capture(event, { ...common(), ...properties });
}

/** ENG-10: the opaque member id; PostHog merges the anonymous id into it. No traits are sent. */
export function identifyMember(memberId: string) {
  client?.identify(memberId);
}

export function resetAnalytics() {
  client?.reset();
}

/** Expo Router path, never params, so ids and search text stay out of the event. */
export function trackScreen(path: string) {
  client?.screen(path, common());
}

export { AnalyticsEvent };
