import { reportError } from '~/core/analytics/report-error';
import { apiFailure, WebErrorCode, type ActionResult, type ApiFailure } from '~/core/api/api-errors';
import { isAppleCancel, signInWithAppleJs, type AppleSignInResult } from '../apple-sign-in';
import { isFacebookCancel, loadFacebookSdk, loginWithFacebookJs } from '../facebook-login';
import { renderGoogleButton } from '../google-identity';
import { ref } from 'vue';
import { useI18n, useRuntimeConfig } from '#imports';

/**
 * ENG-306: Google, Apple and Facebook for sign-in and for linking in Settings. Which
 * providers this deployment has credentials for (a provider without a client id is
 * hidden; with none at all the sign-in card starts straight at the email field), the
 * Apple redirect fallback to this origin, SDK loading and token acquisition. Components
 * read provider config only from here (ENG-261). A provider that fails to load or answer
 * is reported and reads as `PROVIDER_UNAVAILABLE`; the member closing a popup is no failure.
 */
export function useSocialProviders() {
  const config = useRuntimeConfig().public;
  const googleClientId = String(config.googleClientId || '');
  const facebookAppId = String(config.facebookAppId || '');
  const appleServicesId = String(config.appleServicesId || '');
  const appleRedirectUri =
    String(config.appleRedirectUri || '') || (import.meta.client ? window.location.origin : '');
  const { locale } = useI18n();
  const facebookReady = ref(false);

  function unavailable(error: unknown, context: string): ApiFailure {
    reportError(error, context);
    return apiFailure(WebErrorCode.PROVIDER_UNAVAILABLE);
  }

  /** Renders Google's own button into `container`; `onIdToken` runs once per completed sign-in. */
  async function mountGoogle(
    container: HTMLElement,
    onIdToken: (idToken: string) => void,
  ): Promise<ApiFailure | null> {
    try {
      await renderGoogleButton(container, { clientId: googleClientId, locale: locale.value, onIdToken });
      return null;
    } catch (error) {
      return unavailable(error, 'auth.google');
    }
  }

  /**
   * Loads the Facebook SDK ahead of the click: `FB.login` opens a popup, which browsers
   * only allow synchronously inside the click handler. `facebookReady` turns true once loaded.
   */
  async function loadFacebook(): Promise<ApiFailure | null> {
    if (!facebookAppId) return null;
    try {
      await loadFacebookSdk(facebookAppId);
      facebookReady.value = true;
      return null;
    } catch (error) {
      return unavailable(error, 'auth.facebookSdk');
    }
  }

  /** The Facebook access token; `data` is `null` when the member closed the popup. */
  async function facebookToken(): Promise<ActionResult<string | null>> {
    try {
      return { data: await loginWithFacebookJs(), failure: null };
    } catch (error) {
      if (isFacebookCancel(error)) return { data: null, failure: null };
      return { data: null, failure: unavailable(error, 'auth.facebook') };
    }
  }

  /** Apple's identity token and nonce; `data` is `null` when the member closed the popup. */
  async function appleToken(): Promise<ActionResult<AppleSignInResult | null>> {
    try {
      return {
        data: await signInWithAppleJs({ servicesId: appleServicesId, redirectUri: appleRedirectUri }),
        failure: null,
      };
    } catch (error) {
      if (isAppleCancel(error)) return { data: null, failure: null };
      return { data: null, failure: unavailable(error, 'auth.apple') };
    }
  }

  return {
    googleClientId,
    facebookAppId,
    appleServicesId,
    any: !!(googleClientId || facebookAppId || appleServicesId),
    facebookReady,
    mountGoogle,
    loadFacebook,
    facebookToken,
    appleToken,
  };
}
