import { useState } from 'react';
import { attempt, fail, ok, type Result } from '@/core/api';
import {
  linkAppleIdentity,
  linkFacebookIdentity,
  linkGoogleIdentity,
  unlinkIdentity,
} from '@/core/api/__generated__/users/users';
import { getAppleCredential, getFacebookCredential, getGoogleIdToken } from '@/features/auth';
import { reportError } from '@/core/observability';
import { useReloadAccount } from './use-reload-account';

/** ACC-21, ACC-22, ACC-106: link Google / Apple / Facebook with the native sheet, unlink while another method remains. */
export function useIdentities() {
  const [pending, setPending] = useState<string | null>(null);
  const reload = useReloadAccount();

  async function run(key: string, work: () => Promise<Result | null>): Promise<Result | null> {
    setPending(key);
    try {
      const result = await work();
      if (result?.ok) await reload();
      return result;
    } catch (e) {
      reportError(e, 'settings.identities');
      return fail({ code: 'SOCIAL_FAILED' });
    } finally {
      setPending(null);
    }
  }

  const linkGoogle = () =>
    run('GOOGLE', async () => {
      const idToken = await getGoogleIdToken();
      if (!idToken) return null;
      const result = await attempt(() => linkGoogleIdentity({ idToken }));
      return result.ok ? ok() : result;
    });

  const linkFacebook = () =>
    run('FACEBOOK', async () => {
      const credential = await getFacebookCredential();
      if (!credential) return null;
      const result = await attempt(() =>
        linkFacebookIdentity({
          token: credential.token,
          kind: credential.kind,
          nonce: credential.nonce ?? undefined,
        }),
      );
      return result.ok ? ok() : result;
    });

  const linkApple = () =>
    run('APPLE', async () => {
      const credential = await getAppleCredential();
      if (!credential) return null;
      const result = await attempt(() =>
        linkAppleIdentity({
          identityToken: credential.idToken,
          rawNonce: credential.rawNonce,
          authorizationCode: credential.authorizationCode ?? undefined,
        }),
      );
      return result.ok ? ok() : result;
    });

  const unlink = (id: string) =>
    run(id, async () => {
      const result = await attempt(() => unlinkIdentity(id));
      return result.ok ? ok() : result;
    });

  return { linkGoogle, linkApple, linkFacebook, unlink, pending };
}
