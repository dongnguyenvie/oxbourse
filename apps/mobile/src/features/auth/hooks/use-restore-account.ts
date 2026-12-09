import { attempt, ok, usePending } from '@/core/api';
import { restoreAccount as restoreAccountRequest } from '@/core/api/__generated__/users/users';
import { deviceInput } from '../device-input';
import type { AuthResult } from '../errors';
import { useCompleteSignIn } from './use-complete-sign-in';

/** ACC-62, ACC-103: `restoreAccount` with the token from the sign-in error, then signs in. */
export function useRestoreAccount() {
  const { pending, track } = usePending();
  const complete = useCompleteSignIn();
  const restoreAccount = (restoreToken: string): Promise<AuthResult> =>
    track(async () => {
      const result = await attempt(() => restoreAccountRequest({ restoreToken, device: deviceInput() }));
      if (!result.ok) return result;
      await complete(result.value.session);
      return ok();
    });
  return { restoreAccount, pending };
}
