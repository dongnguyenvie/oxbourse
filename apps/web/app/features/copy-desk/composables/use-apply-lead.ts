import { ref } from 'vue';
import { applyLeadTrader } from '~/core/api/__generated__/member/copytrading/copytrading';
import type { LeadApplication } from '~/core/api/__generated__/member/models';
import { errorFailure, type ActionResult } from '~/core/api/api-errors';
import { LEAD_BIO_MAX, LEAD_NICKNAME_MAX, LEAD_NICKNAME_MIN } from '@repo/core';
import { invalid } from '../copy-desk-format';

/** XUI-21: `applyLeadTrader` (CPY-5); a nickname or bio out of bounds never reaches the API. */
export function useApplyLead() {
  const pending = ref(false);

  async function apply(nickname: string, bio: string): Promise<ActionResult<LeadApplication>> {
    const name = nickname.trim();
    const about = bio.trim();
    const length = [...name].length;
    if (length < LEAD_NICKNAME_MIN || length > LEAD_NICKNAME_MAX || [...about].length > LEAD_BIO_MAX) {
      return { data: null, failure: invalid() };
    }
    pending.value = true;
    try {
      return {
        data: (await applyLeadTrader({ nickname: name, ...(about ? { bio: about } : {}) })).application,
        failure: null,
      };
    } catch (error) {
      return { data: null, failure: errorFailure(error) };
    } finally {
      pending.value = false;
    }
  }

  return { apply, pending };
}
