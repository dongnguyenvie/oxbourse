import { confirmPhoneChange, requestPhoneChange } from '~/core/api/__generated__/member/users/users';
import { RequestPhoneChangeInputLocale } from '~/core/api/__generated__/member/models';
import { errorFailure, type ActionResult, type ApiFailure } from '~/core/api/api-errors';
import { computed, ref } from 'vue';
import { useI18n } from '#imports';

/** ACC-156: `requestPhoneChange` texts a code to the new number, `confirmPhoneChange` applies it. */
export function usePhoneChange() {
  const { locale } = useI18n();
  const pending = ref(0);
  const busy = computed(() => pending.value > 0);

  /** Hands back when "Send a new code" is allowed. */
  async function requestCode(newPhone: string, country: string): Promise<ActionResult<string>> {
    pending.value++;
    try {
      const { request } = await requestPhoneChange({
        newPhone,
        country: country || undefined,
        locale: locale.value === 'vi' ? RequestPhoneChangeInputLocale.vi : RequestPhoneChangeInputLocale.en,
      });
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
      await confirmPhoneChange({ code });
      return null;
    } catch (e) {
      return errorFailure(e);
    } finally {
      pending.value--;
    }
  }

  return { busy, requestCode, confirmCode };
}
