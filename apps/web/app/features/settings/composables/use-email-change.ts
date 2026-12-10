import { confirmEmailChange, requestEmailChange } from '~/core/api/__generated__/member/users/users';
import { RequestEmailChangeRequestLocale } from '~/core/api/__generated__/member/models';
import { errorFailure, type ActionResult, type ApiFailure } from '~/core/api/api-errors';
import { useStepUp } from '~/features/auth';
import { computed, ref } from 'vue';
import { useI18n } from '#imports';

/** ACC-47 / ACC-48 / ACC-101: `requestEmailChange` sends a code to the new address, `confirmEmailChange` applies it. */
export function useEmailChange() {
  const { locale } = useI18n();
  const pending = ref(0);
  const busy = computed(() => pending.value > 0);
  const { withStepUp } = useStepUp();

  /** Hands back when "Send a new code" is allowed. */
  async function requestCode(newEmail: string): Promise<ActionResult<string>> {
    pending.value++;
    try {
      // SEC-9: asks for the step-up code first when the API wants it.
      const { request } = await withStepUp(() =>
        requestEmailChange({
          newEmail,
          locale:
            locale.value === 'vi' ? RequestEmailChangeRequestLocale.vi : RequestEmailChangeRequestLocale.en,
        }),
      );
      return { data: request.resendAvailableAt, failure: null };
    } catch (e) {
      return { data: null, failure: errorFailure(e) };
    } finally {
      pending.value--;
    }
  }

  async function confirmCode(code: string): Promise<ApiFailure | null> {
    pending.value++;
    try {
      await confirmEmailChange({ code });
      return null;
    } catch (e) {
      return errorFailure(e);
    } finally {
      pending.value--;
    }
  }

  return { busy, requestCode, confirmCode };
}
