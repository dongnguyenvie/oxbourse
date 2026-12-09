import { loadScript } from './script-loader';

/**
 * Facebook JS SDK login (ACC-177). The popup returns an access token, which the
 * API verifies through Graph `debug_token` (ACC-171); the token is never kept.
 */

const FACEBOOK_SDK_SRC = 'https://connect.facebook.net/en_US/sdk.js';
const GRAPH_VERSION = 'v21.0';

interface FacebookLoginResponse {
  status: string;
  authResponse?: { accessToken: string } | null;
}

interface FacebookSdk {
  init(config: { appId: string; cookie: boolean; xfbml: boolean; version: string }): void;
  login(callback: (response: FacebookLoginResponse) => void, options: { scope: string }): void;
  logout(callback?: () => void): void;
}

declare global {
  interface Window {
    FB?: FacebookSdk;
  }
}

/** Raised when the member closes the popup or declines; not an error worth showing. */
export class FacebookCancelled extends Error {}

export function isFacebookCancel(error: unknown): boolean {
  return error instanceof FacebookCancelled;
}

/**
 * Loads and initialises the SDK. Call it before the click: `FB.login` opens a
 * popup, which browsers only allow synchronously inside the click handler.
 */
export async function loadFacebookSdk(appId: string): Promise<void> {
  await loadScript(FACEBOOK_SDK_SRC);
  window.FB?.init({ appId, cookie: false, xfbml: false, version: GRAPH_VERSION });
}

/** Opens the Facebook popup (the SDK must be loaded). Resolves the access token. */
export function loginWithFacebookJs(): Promise<string> {
  return new Promise((resolve, reject) => {
    const fb = window.FB;
    if (!fb) return reject(new Error('Facebook SDK unavailable'));
    fb.login(
      (response) => {
        const token = response.authResponse?.accessToken;
        if (!token) return reject(new FacebookCancelled());
        fb.logout();
        resolve(token);
      },
      { scope: 'public_profile,email' },
    );
  });
}
