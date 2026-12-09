import {
  GoogleSignin,
  isCancelledResponse,
  isErrorWithCode,
  statusCodes,
} from '@react-native-google-signin/google-signin';
import { GOOGLE_IOS_CLIENT_ID, GOOGLE_WEB_CLIENT_ID } from '@/core/config';
import { ignoreError } from '@/core/observability';

let configured = false;

/** The Google button is hidden until a client id is configured. */
export function isGoogleAvailable(): boolean {
  return !!(GOOGLE_WEB_CLIENT_ID || GOOGLE_IOS_CLIENT_ID);
}

function configure() {
  if (configured) return;
  // The web client id is the `aud` of the id token on Android; the API accepts every configured id (ACC-13).
  GoogleSignin.configure({
    webClientId: GOOGLE_WEB_CLIENT_ID,
    iosClientId: GOOGLE_IOS_CLIENT_ID,
  });
  configured = true;
}

/** Native Google sheet; resolves the id token, or null when the member cancels. Needs a dev build. */
export async function getGoogleIdToken(): Promise<string | null> {
  configure();
  try {
    await GoogleSignin.hasPlayServices({ showPlayServicesUpdateDialog: true });
    const response = await GoogleSignin.signIn();
    if (isCancelledResponse(response)) return null;
    // Sign out of the Google SDK so the next attempt shows the account picker again.
    await GoogleSignin.signOut().catch(ignoreError('not signed in to Google'));
    return response.data.idToken;
  } catch (error) {
    if (
      isErrorWithCode(error) &&
      (error.code === statusCodes.SIGN_IN_CANCELLED || error.code === statusCodes.IN_PROGRESS)
    )
      return null;
    throw error;
  }
}
