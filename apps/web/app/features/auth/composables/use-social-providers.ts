import { reportError } from '~/core/analytics/report-error';
import { apiFailure, WebErrorCode, type ApiFailure } from '~/core/api/api-errors';
import { renderGoogleButton } from '../google-identity';
import { useI18n, useRuntimeConfig } from '#imports';

/**
 * ENG-306: Google for sign-in and for linking in Settings. Whether this deployment has a
 * client id (without one the sign-in card starts straight at the email field), SDK loading
 * and token acquisition. Components read provider config only from here (ENG-261). A provider
 * that fails to load is reported and reads as `PROVIDER_UNAVAILABLE`.
 */
export function useSocialProviders() {
  const config = useRuntimeConfig().public;
  const googleClientId = String(config.googleClientId || '');
  const { locale } = useI18n();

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

  return { googleClientId, any: !!googleClientId, mountGoogle };
}
