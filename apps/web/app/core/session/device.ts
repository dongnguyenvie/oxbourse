import type { SessionDevice } from './session-types';

const DEVICE_ID_KEY = 'hf_device_id';

/** Used when storage is blocked (private mode, disabled site data): one id per tab load. */
let volatileDeviceId: string | null = null;

/**
 * Random id per browser (ACC-33). It is not a secret — it only lets the API
 * replace this browser's previous session on sign-in instead of piling up
 * sessions — so localStorage is the right place for it.
 */
export function getDeviceId(): string {
  try {
    const stored = localStorage.getItem(DEVICE_ID_KEY);
    if (stored) return stored;
    const id = crypto.randomUUID();
    localStorage.setItem(DEVICE_ID_KEY, id);
    return id;
  } catch {
    // Storage blocked (private mode): one id for this page's lifetime.
    volatileDeviceId ??= crypto.randomUUID();
    return volatileDeviceId;
  }
}

/** Headers every API call from the web carries. */
export function deviceHeaders(): Record<string, string> {
  return { 'x-device-id': getDeviceId(), 'x-platform': 'web' };
}

/** "Chrome on macOS" — what Settings → Sessions shows for this browser (ACC-35). */
function describeBrowser(userAgent: string): string {
  const browser = /Edg\//.test(userAgent)
    ? 'Edge'
    : /OPR\//.test(userAgent)
      ? 'Opera'
      : /Firefox\//.test(userAgent)
        ? 'Firefox'
        : /Chrome\//.test(userAgent)
          ? 'Chrome'
          : /Safari\//.test(userAgent)
            ? 'Safari'
            : 'Browser';
  const os = /iPhone|iPad/.test(userAgent)
    ? 'iOS'
    : /Android/.test(userAgent)
      ? 'Android'
      : /Mac OS X/.test(userAgent)
        ? 'macOS'
        : /Windows/.test(userAgent)
          ? 'Windows'
          : /Linux/.test(userAgent)
            ? 'Linux'
            : null;
  return os ? `${browser} on ${os}` : browser;
}

export function sessionDevice(): SessionDevice {
  return { deviceId: getDeviceId(), platform: 'WEB', deviceName: describeBrowser(navigator.userAgent) };
}
