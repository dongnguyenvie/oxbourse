import type { MemberStatus } from '@repo/core';
import type {
  AdminAccountInfo,
  AdminSessionInfo,
  AdminSignInMethod,
  AdminUserSections,
  AuditEntry,
} from '~/core/api/__generated__/admin/models';
import { adminAuditLog } from '~/core/api/__generated__/admin/admin-audit/admin-audit';
import { adminUser } from '~/core/api/__generated__/admin/admin-users/admin-users';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall } from '~/features/admin';
import { type MaybeRefOrGetter, ref, toValue, watch } from 'vue';

/*
 * The member detail endpoint answers typed sections (`AdminUserSections`, admin.md Member detail);
 * they are read once into `AdminUserDetail`, the shape the detail tabs show.
 */

export type AdminUserSession = AdminSessionInfo;

export interface AdminUserDetail {
  id: string;
  account: Omit<AdminAccountInfo, 'signInMethods' | 'status'> & {
    status: MemberStatus;
    signInMethods: AdminSignInMethod[];
  };
  profile: {
    firstName: string | null;
    locale: string | null;
  };
  moderationHistory: AuditEntry[];
  sessions: AdminUserSession[];
}

function toDetail(id: string, sections: AdminUserSections, history: AuditEntry[]): AdminUserDetail {
  const { account, member } = sections;
  return {
    id,
    account: {
      ...account,
      status: account.status as MemberStatus,
      signInMethods: account.signInMethods ?? [],
    },
    profile: {
      firstName: member.firstName,
      locale: member.locale,
    },
    moderationHistory: history,
    sessions: sections.sessions ?? [],
  };
}

/** One member's detail (ADM-17, ADM-19). `reload` runs after every action so the page shows the new state. */
export function useAdminUser(id: MaybeRefOrGetter<string>) {
  const user = ref<AdminUserDetail | null>(null);
  const loading = ref(true);
  const failure = ref<ApiFailure | null>(null);

  async function refresh() {
    const userId = toValue(id);
    const [detail, history] = await Promise.all([
      adminCall(() => adminUser(userId)),
      adminCall(() => adminAuditLog({ targetUserId: userId, first: 50 })),
    ]);
    loading.value = false;
    failure.value = detail.failure;
    if (!detail.failure) {
      user.value = toDetail(detail.data.id, detail.data.sections, history.data?.data ?? []);
    }
  }

  watch(
    () => toValue(id),
    () => {
      loading.value = true;
      user.value = null;
      void refresh();
    },
    { immediate: true },
  );

  return { user, loading, failure, refresh };
}
