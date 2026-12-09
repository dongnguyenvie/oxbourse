import { linkGoogleIdentity } from '~/core/api/__generated__/member/users/users';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';

/** ACC-21, ACC-106: links a Google identity to the signed-in account from a provider token. */
export function useIdentityLinks() {
  async function attempt(call: () => Promise<unknown>): Promise<ApiFailure | null> {
    try {
      await call();
      return null;
    } catch (e) {
      return errorFailure(e);
    }
  }

  const linkGoogle = (idToken: string) => attempt(() => linkGoogleIdentity({ idToken }));

  return { linkGoogle };
}
