/**
 * ENG-154: the only reader of `process.env` in the app (Expo inlines `EXPO_PUBLIC_*` at bundle
 * time, and only for a literal `process.env.EXPO_PUBLIC_X`). `.env.example` lists exactly these.
 * `app.config.ts` runs in Node at build time and reads its own copy of the native-plugin ids.
 */
const API_BASE = (process.env.EXPO_PUBLIC_API_URL ?? 'http://localhost:7001').replace(/\/+$/, '');

/** Base URL of the Rust API (REST under `/v1`). */
export const API_URL = API_BASE;

/** The realtime endpoint over WebSocket (`http` → `ws`, `https` → `wss`). */
export const WS_URL = `${API_URL.replace(/^http/, 'ws')}/v1/realtime`;

/** Google Sign-In client ids; the button is hidden without one. */
export const GOOGLE_WEB_CLIENT_ID = process.env.EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID || undefined;
export const GOOGLE_IOS_CLIENT_ID = process.env.EXPO_PUBLIC_GOOGLE_IOS_CLIENT_ID || undefined;

/** ACC-178: without a Facebook app id the button is hidden. */
export const FACEBOOK_APP_ID = process.env.EXPO_PUBLIC_FACEBOOK_APP_ID || undefined;

export const SENTRY_DSN = process.env.EXPO_PUBLIC_SENTRY_DSN || undefined;
export const POSTHOG_KEY = process.env.EXPO_PUBLIC_POSTHOG_KEY || undefined;
/** PostHog EU cloud (ENG-9). */
export const POSTHOG_HOST = process.env.EXPO_PUBLIC_POSTHOG_HOST || 'https://eu.i.posthog.com';

/**
 * Demo builds only (ACC-155, ACC-160): the catch-all inbox where the API's `SMS_PROVIDER=email`
 * sandbox mails the SMS code, and its mailbox domain (unset = `phone.test`). No hint without an inbox.
 */
export const DEMO_INBOX_URL = process.env.EXPO_PUBLIC_DEMO_INBOX_URL || undefined;
export const DEMO_SMS_EMAIL_DOMAIN = process.env.EXPO_PUBLIC_DEMO_SMS_EMAIL_DOMAIN || undefined;

export type AppEnvironment = 'development' | 'staging' | 'production';

const configuredEnv = process.env.EXPO_PUBLIC_APP_ENV;
export const ENVIRONMENT: AppEnvironment =
  configuredEnv === 'staging' || configuredEnv === 'production' || configuredEnv === 'development'
    ? configuredEnv
    : __DEV__
      ? 'development'
      : 'production';
