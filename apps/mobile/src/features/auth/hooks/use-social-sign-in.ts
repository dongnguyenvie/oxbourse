import { useState } from 'react';
import { attempt as call, fail, ok } from '@/core/api';
import {
  signInWithApple as signInWithAppleRequest,
  signInWithFacebook as signInWithFacebookRequest,
  signInWithGoogle as signInWithGoogleRequest,
} from '@/core/api/__generated__/auth/auth';
import { AnalyticsEvent, reportError, track } from '@/core/observability';
import { getAppleCredential } from '../apple';
import { deviceInput } from '../device-input';
import type { AuthResult } from '../errors';
import { getFacebookCredential } from '../facebook';
import { getGoogleIdToken } from '../google';
import { useCompleteSignIn } from './use-complete-sign-in';
import { useCurrentConsent } from './use-current-consent';
import { useOpenRestore } from './use-open-restore';

type Provider = 'google' | 'apple' | 'facebook';

/**
 * Google, Apple and Facebook buttons on Welcome: native sheet → API. Each sign-in resolves its failure
 * (ENG-362), or null when the member cancelled or the restore / banned screen took over; `pending` is the provider in flight.
 */
export function useSocialSignIn() {
  const [pending, setPending] = useState<Provider | null>(null);
  const fetchConsent = useCurrentConsent();
  const complete = useCompleteSignIn();
  const openRestore = useOpenRestore();

  async function attempt(
    provider: Provider,
    flow: () => Promise<AuthResult | null>,
  ): Promise<AuthResult | null> {
    track(AnalyticsEvent.SIGN_IN_STARTED, { method: provider });
    setPending(provider);
    try {
      const result = await flow();
      return result && !result.ok && openRestore(result.error) ? null : result;
    } catch (e) {
      reportError(e, `auth.social.${provider}`);
      return fail({ code: 'SOCIAL_FAILED' });
    } finally {
      setPending(null);
    }
  }

  const signInWithGoogle = () =>
    attempt('google', async () => {
      const idToken = await getGoogleIdToken();
      if (!idToken) return null;
      const consent = await fetchConsent();
      const result = await call(() => signInWithGoogleRequest({ idToken, consent, device: deviceInput() }));
      if (!result.ok) return fail(result.error);
      await complete(result.value.session);
      return ok();
    });

  const signInWithApple = () =>
    attempt('apple', async () => {
      const credential = await getAppleCredential();
      if (!credential) return null;
      const consent = await fetchConsent();
      const result = await call(() =>
        signInWithAppleRequest({
          identityToken: credential.idToken,
          rawNonce: credential.rawNonce,
          // ACC-17: exchanged for a refresh token so deletion can revoke the Apple grant.
          authorizationCode: credential.authorizationCode ?? undefined,
          fullName:
            credential.firstName || credential.lastName
              ? { givenName: credential.firstName ?? undefined, familyName: credential.lastName ?? undefined }
              : undefined,
          consent,
          device: deviceInput(),
        }),
      );
      if (!result.ok) return fail(result.error);
      await complete(result.value.session);
      return ok();
    });

  const signInWithFacebook = () =>
    attempt('facebook', async () => {
      const credential = await getFacebookCredential();
      if (!credential) return null;
      const consent = await fetchConsent();
      const result = await call(() =>
        signInWithFacebookRequest({
          token: credential.token,
          kind: credential.kind,
          nonce: credential.nonce ?? undefined,
          consent,
          device: deviceInput(),
        }),
      );
      if (!result.ok) return fail(result.error);
      await complete(result.value.session);
      return ok();
    });

  return { signInWithGoogle, signInWithApple, signInWithFacebook, pending };
}
