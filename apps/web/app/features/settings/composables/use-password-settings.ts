import { changePassword, myPassword, setPassword } from '~/core/api/__generated__/member/auth/auth';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { useStepUp } from '~/features/auth';
import { ref } from 'vue';

/**
 * ACC-201, ACC-202, WEB-76: whether the member has a password, setting a first one (through the
 * step-up dialog when the server asks for it, SEC-9) and changing it with the current one.
 */
export function usePasswordSettings() {
  const hasPassword = ref<boolean | null>(null);
  const busy = ref(false);
  const { withStepUp } = useStepUp();

  async function refresh(): Promise<ApiFailure | null> {
    try {
      hasPassword.value = (await myPassword()).hasPassword;
      return null;
    } catch (e) {
      return errorFailure(e);
    }
  }

  async function attempt(call: () => Promise<unknown>): Promise<ApiFailure | null> {
    busy.value = true;
    try {
      await call();
      hasPassword.value = true;
      return null;
    } catch (e) {
      return errorFailure(e);
    } finally {
      busy.value = false;
    }
  }

  const set = (password: string) => attempt(() => withStepUp(() => setPassword({ password })));
  const change = (currentPassword: string, newPassword: string) =>
    attempt(() => changePassword({ currentPassword, newPassword }));

  return { hasPassword, busy, refresh, set, change };
}
