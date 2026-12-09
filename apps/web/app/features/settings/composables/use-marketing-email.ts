import {
  marketingEmailConsent,
  setMarketingEmailOptIn,
} from '~/core/api/__generated__/member/notifications/notifications';
import { SetMarketingEmailOptInInputBodySource } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';

/**
 * MKT-4: the marketing email consent. Settings switches it at once and
 * switches back if the save fails; onboarding saves it with source ONBOARDING.
 */
export function useMarketingEmail() {
  const optIn = ref(false);
  const loaded = ref(false);
  const saving = ref(false);

  async function refresh() {
    try {
      optIn.value = !!(await marketingEmailConsent()).consent.optIn;
      loaded.value = true;
    } catch {
      // Not loaded: the setting stays disabled.
      optIn.value = false;
      loaded.value = false;
    }
  }

  async function choose(
    value: boolean,
    source: SetMarketingEmailOptInInputBodySource = SetMarketingEmailOptInInputBodySource.SETTINGS,
  ): Promise<ApiFailure | null> {
    const previous = optIn.value;
    optIn.value = value;
    saving.value = true;
    try {
      optIn.value = (await setMarketingEmailOptIn({ optIn: value, source })).consent.optIn;
      return null;
    } catch (e) {
      optIn.value = previous;
      return errorFailure(e);
    } finally {
      saving.value = false;
    }
  }

  return { optIn, loaded, saving, refresh, choose };
}
