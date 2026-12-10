import { authMethods } from '~/core/api/__generated__/member/auth/auth';
import { reportError } from '~/core/analytics/report-error';
import { onMounted, ref } from 'vue';

/** What the API answers before it is asked: the defaults of ACC-197 (password on, codes off). */
const DEFAULTS = { password: true, emailCode: false } as const;

/**
 * ACC-197, WEB-75: which member sign-in methods this deployment has on, read from the public
 * `authMethods` once the screen mounts. Until then, and when the call fails, the defaults hold,
 * so the password form is never hidden behind a network error.
 */
export function useAuthMethods() {
  const password = ref<boolean>(DEFAULTS.password);
  const emailCode = ref<boolean>(DEFAULTS.emailCode);
  const loaded = ref(false);

  async function refresh() {
    try {
      const m = await authMethods();
      password.value = m.password;
      emailCode.value = m.emailCode;
    } catch (error) {
      reportError(error, 'auth.methods');
    } finally {
      loaded.value = true;
    }
  }

  onMounted(refresh);

  return { password, emailCode, loaded, refresh };
}
