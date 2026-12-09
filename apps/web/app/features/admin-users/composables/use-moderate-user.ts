import { adminModerateUser } from '~/core/api/__generated__/admin/admin-moderation/admin-moderation';
import type { SanctionInput } from '~/core/api/__generated__/admin/models';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall } from '~/features/admin';

/** Warn / clear content / suspend / ban / restore a member from their page (ADM-13, MOD-16). */
export function useModerateUser() {
  async function moderate(userId: string, sanction: SanctionInput, note: string): Promise<ApiFailure | null> {
    return (await adminCall(() => adminModerateUser(userId, { ...sanction, note }))).failure;
  }

  return { moderate };
}
