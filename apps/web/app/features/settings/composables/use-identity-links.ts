import {
  linkAppleIdentity,
  linkFacebookIdentity,
  linkGoogleIdentity,
} from '~/core/api/__generated__/member/users/users';
import {
  LinkFacebookIdentityInputKind,
  type LinkAppleIdentityInput,
} from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';

/** ACC-21, ACC-106: links a Google, Apple or Facebook identity to the signed-in account from a provider token. */
export function useIdentityLinks() {
  const appleBusy = ref(false);
  const facebookBusy = ref(false);

  async function attempt(call: () => Promise<unknown>, busy?: typeof appleBusy): Promise<ApiFailure | null> {
    if (busy) busy.value = true;
    try {
      await call();
      return null;
    } catch (e) {
      return errorFailure(e);
    } finally {
      if (busy) busy.value = false;
    }
  }

  const linkGoogle = (idToken: string) => attempt(() => linkGoogleIdentity({ idToken }));
  const linkApple = (input: LinkAppleIdentityInput) => attempt(() => linkAppleIdentity(input), appleBusy);
  const linkFacebook = (token: string) =>
    attempt(
      () => linkFacebookIdentity({ token, kind: LinkFacebookIdentityInputKind.ACCESS_TOKEN }),
      facebookBusy,
    );

  return { linkGoogle, linkApple, linkFacebook, appleBusy, facebookBusy };
}
