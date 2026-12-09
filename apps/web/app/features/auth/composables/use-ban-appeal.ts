import { submitBanAppeal } from '~/core/api/__generated__/member/moderation/moderation';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';
import { useI18n } from '#imports';

/** MOD-89: files the appeal with the single-use token the refused sign-in handed back. */
export function useBanAppeal() {
  const { locale } = useI18n();
  const pending = ref(false);

  async function submit(appealToken: string, message: string): Promise<ApiFailure | null> {
    pending.value = true;
    try {
      await submitBanAppeal({ appealToken, message, locale: locale.value === 'vi' ? 'vi' : 'en' });
      return null;
    } catch (error) {
      return errorFailure(error);
    } finally {
      pending.value = false;
    }
  }

  return { pending, submit };
}
