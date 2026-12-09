import { requestEmailOtp, requestPhoneOtp } from '~/core/api/__generated__/member/auth/auth';
import { errorFailure, type ActionResult } from '~/core/api/api-errors';
import type { EmailChallenge, PhoneChallenge } from '../auth-types';
import { ref } from 'vue';
import { useI18n } from '#imports';

/** ACC-1, ACC-7, ACC-150: sends a sign-in code by email or SMS, first time or "Send a new code", in the UI locale. */
export function useOtpRequest() {
  const { locale } = useI18n();
  const pending = ref(false);

  /** The locale the API accepts: anything but Vietnamese is English. */
  function apiLocale(): 'en' | 'vi' {
    return locale.value === 'vi' ? 'vi' : 'en';
  }

  async function requestEmail(address: string): Promise<ActionResult<EmailChallenge>> {
    pending.value = true;
    try {
      const data = await requestEmailOtp({ email: address, locale: apiLocale() });
      return { data: { email: address, ...data.challenge }, failure: null };
    } catch (error) {
      return { data: null, failure: errorFailure(error) };
    } finally {
      pending.value = false;
    }
  }

  /** `country` (ISO code) reads a national number; an E.164 `number` does without it. */
  async function requestPhone(number: string, country: string): Promise<ActionResult<PhoneChallenge>> {
    pending.value = true;
    try {
      const data = await requestPhoneOtp({
        phone: number,
        country: country || undefined,
        locale: apiLocale(),
      });
      return { data: { phone: number, country, e164: data.phone, ...data.challenge }, failure: null };
    } catch (error) {
      return { data: null, failure: errorFailure(error) };
    } finally {
      pending.value = false;
    }
  }

  return { pending, requestEmail, requestPhone };
}
