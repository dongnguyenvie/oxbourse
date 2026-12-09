import { blockUser } from '~/core/api/__generated__/member/safety/safety';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';

/** SAF-1..7: `blockUser`, silent for the other member and permanent. */
export function useBlockUser() {
  const pending = ref(false);

  async function block(userId: string): Promise<ApiFailure | null> {
    pending.value = true;
    try {
      await blockUser({ userId });
      return null;
    } catch (e) {
      return errorFailure(e);
    } finally {
      pending.value = false;
    }
  }

  return { pending, block };
}
