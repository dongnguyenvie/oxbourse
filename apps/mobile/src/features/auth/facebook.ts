import { randomUUID } from 'expo-crypto';
import { Platform } from 'react-native';
import { FacebookTokenKind } from '@repo/core';
import { FACEBOOK_APP_ID } from '@/core/config';

type FacebookSdk = typeof import('react-native-fbsdk-next');

/**
 * Loaded on first use, not at import: the native module is always linked, but its SDK is only initialised when the
 * config plugin ran (EXPO_PUBLIC_FACEBOOK_APP_ID set at build time). Touching it without that crashes the app at start.
 */
function facebookSdk(): FacebookSdk {
  return require('react-native-fbsdk-next') as FacebookSdk;
}

export type FacebookCredential = {
  token: string;
  kind: FacebookTokenKind;
  /** Limited Login only: the raw nonce the token carries (ACC-172). */
  nonce: string | null;
};

const PERMISSIONS = ['public_profile', 'email'];

/** ACC-178: without a Facebook app id the button is hidden. */
export function isFacebookAvailable(): boolean {
  return !!FACEBOOK_APP_ID;
}

/**
 * Native Facebook login (ACC-177): iOS uses Limited Login and sends the OIDC token with its nonce,
 * Android sends the access token. Null when the member cancels. Needs a dev build.
 */
export async function getFacebookCredential(): Promise<FacebookCredential | null> {
  const { AccessToken, AuthenticationToken, LoginManager } = facebookSdk();
  if (Platform.OS === 'ios') {
    const nonce = randomUUID();
    const result = await LoginManager.logInWithPermissions(PERMISSIONS, 'limited', nonce);
    if (result.isCancelled) return null;
    const auth = await AuthenticationToken.getAuthenticationTokenIOS();
    if (!auth?.authenticationToken) throw new Error('Facebook returned no authentication token');
    // Drop the local Facebook session so the next attempt asks again.
    LoginManager.logOut();
    return { token: auth.authenticationToken, kind: FacebookTokenKind.LIMITED_LOGIN, nonce };
  }
  const result = await LoginManager.logInWithPermissions(PERMISSIONS);
  if (result.isCancelled) return null;
  const access = await AccessToken.getCurrentAccessToken();
  if (!access?.accessToken) throw new Error('Facebook returned no access token');
  LoginManager.logOut();
  return { token: access.accessToken, kind: FacebookTokenKind.ACCESS_TOKEN, nonce: null };
}
