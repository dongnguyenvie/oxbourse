import * as AppleAuthentication from 'expo-apple-authentication';
import { CryptoDigestAlgorithm, digestStringAsync, randomUUID } from 'expo-crypto';
import { Platform } from 'react-native';

export type AppleCredential = {
  idToken: string;
  rawNonce: string;
  authorizationCode: string | null;
  /** Only on the first sign-in with this Apple id (ACC-16). */
  firstName: string | null;
  lastName: string | null;
};

/** iOS only; false on Android and on devices without Sign in with Apple. */
export async function isAppleAvailable(): Promise<boolean> {
  if (Platform.OS !== 'ios') return false;
  return AppleAuthentication.isAvailableAsync();
}

/** Native Apple sheet; Apple gets sha256(rawNonce), the API gets the raw nonce (ACC-13). Null when cancelled. */
export async function getAppleCredential(): Promise<AppleCredential | null> {
  const rawNonce = randomUUID();
  const nonce = await digestStringAsync(CryptoDigestAlgorithm.SHA256, rawNonce);
  try {
    const credential = await AppleAuthentication.signInAsync({
      requestedScopes: [
        AppleAuthentication.AppleAuthenticationScope.FULL_NAME,
        AppleAuthentication.AppleAuthenticationScope.EMAIL,
      ],
      nonce,
    });
    if (!credential.identityToken) throw new Error('Apple returned no identity token');
    return {
      idToken: credential.identityToken,
      rawNonce,
      authorizationCode: credential.authorizationCode,
      firstName: credential.fullName?.givenName ?? null,
      lastName: credential.fullName?.familyName ?? null,
    };
  } catch (error) {
    if ((error as { code?: string }).code === 'ERR_REQUEST_CANCELED') return null;
    throw error;
  }
}
