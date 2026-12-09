import { loadScript } from './script-loader';

/**
 * Sign in with Apple JS in popup mode. Apple puts the nonce we pass into the
 * identity token unchanged; we pass SHA-256(rawNonce) as hex and send the raw
 * nonce to the API, which checks `nonce == sha256(rawNonce)` (ACC-13).
 */

const APPLE_JS_SRC = 'https://appleid.cdn-apple.com/appleauth/static/jsapi/appleid/1/en_US/appleid.auth.js';

interface AppleSignInResponse {
  authorization: { id_token: string; code: string; state?: string };
  /** Only on the first sign-in with this Apple ID (ACC-16). */
  user?: { email?: string; name?: { firstName?: string; lastName?: string } };
}

interface AppleIdAuth {
  init(config: {
    clientId: string;
    scope: string;
    redirectURI: string;
    state?: string;
    nonce?: string;
    usePopup: boolean;
  }): void;
  signIn(): Promise<AppleSignInResponse>;
}

declare global {
  interface Window {
    AppleID?: { auth: AppleIdAuth };
  }
}

export interface AppleSignInResult {
  identityToken: string;
  rawNonce: string;
  /** One-time code the API exchanges for Apple's refresh token, used to revoke the grant later (ACC-107). */
  authorizationCode?: string;
  fullName?: { givenName?: string; familyName?: string };
}

function randomNonce(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(32));
  return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
}

async function sha256Hex(value: string): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(value));
  return Array.from(new Uint8Array(digest), (b) => b.toString(16).padStart(2, '0')).join('');
}

/** Apple's popup closed by the member; not an error worth showing. */
export function isAppleCancel(error: unknown): boolean {
  const code = (error as { error?: string } | null)?.error;
  return code === 'popup_closed_by_user' || code === 'user_cancelled_authorize';
}

/** Opens the Apple popup. Rejects with Apple's `{ error }` when the member cancels. */
export async function signInWithAppleJs(options: {
  servicesId: string;
  redirectUri: string;
}): Promise<AppleSignInResult> {
  await loadScript(APPLE_JS_SRC);
  const auth = window.AppleID?.auth;
  if (!auth) throw new Error('Sign in with Apple JS unavailable');
  const rawNonce = randomNonce();
  auth.init({
    clientId: options.servicesId,
    scope: 'name email',
    redirectURI: options.redirectUri,
    state: randomNonce(),
    nonce: await sha256Hex(rawNonce),
    usePopup: true,
  });
  const response = await auth.signIn();
  const name = response.user?.name;
  return {
    identityToken: response.authorization.id_token,
    rawNonce,
    authorizationCode: response.authorization.code || undefined,
    fullName: name ? { givenName: name.firstName, familyName: name.lastName } : undefined,
  };
}
