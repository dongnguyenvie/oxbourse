/**
 * The app's identity (ENG-497): every Boilerplate value that infrastructure needs comes from here,
 * so `src/core` holds no product name, scheme or key prefix of its own. Keep it in step with
 * `app.json` (`scheme`, `ios.bundleIdentifier`, `android.package`). The palette is `colors.ts`.
 */

/** Bundle id, for the release name where the runtime reports none (Expo Go). */
/** WebSocket subprotocol of the realtime endpoint (`GET /v1/realtime`). */
export const REALTIME_PROTOCOL = 'app.realtime.v1';

export const APP_ID = 'com.example.boilerplate';

const STORAGE_PREFIX = 'app.';

/** A device-storage key (AsyncStorage, SecureStore) under the app's prefix: `storageKey('deviceId')` is `app.deviceId`. */
export function storageKey(name: string) {
  return `${STORAGE_PREFIX}${name}`;
}
