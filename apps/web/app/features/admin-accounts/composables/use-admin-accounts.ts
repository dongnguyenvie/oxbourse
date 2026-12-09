import type { Account } from '~/core/api/__generated__/admin/models';
import {
  adminAccounts,
  adminCreateAccount,
  adminDisableAccount,
  adminEnableAccount,
  adminResetTotp,
  adminSetAccountRole,
} from '~/core/api/__generated__/admin/admin-accounts/admin-accounts';
import type { RoleName } from '@repo/core';
import type { ActionResult, ApiFailure } from '~/core/api/api-errors';
import { adminCall } from '~/features/admin';
import { ref } from 'vue';

export type AdminAccountRow = Account;

export interface AdminInvite {
  temporaryPassword: string;
  inviteEmailQueued: boolean;
}

/** Admin accounts (admin.md Admin accounts, `admin:write`). Every change replaces its row with the API's answer. */
export function useAdminAccounts() {
  const accounts = ref<AdminAccountRow[]>([]);
  const loading = ref(true);
  const failure = ref<ApiFailure | null>(null);
  /** Id of the row with a change in flight. */
  const pending = ref<string | null>(null);

  async function refresh() {
    const result = await adminCall(() => adminAccounts());
    loading.value = false;
    failure.value = result.failure;
    if (!result.failure) accounts.value = result.data.accounts ?? [];
  }

  function replace(account: AdminAccountRow) {
    accounts.value = accounts.value.map((row) => (row.id === account.id ? account : row));
  }

  async function change(
    adminId: string,
    run: () => Promise<ActionResult<AdminAccountRow>>,
  ): Promise<ApiFailure | null> {
    pending.value = adminId;
    const result = await run();
    pending.value = null;
    failure.value = result.failure;
    if (result.data) replace(result.data);
    return result.failure;
  }

  const setRole = (adminId: string, role: RoleName) =>
    change(adminId, () => adminCall(() => adminSetAccountRole(adminId, { role })));

  const disable = (adminId: string) => change(adminId, () => adminCall(() => adminDisableAccount(adminId)));

  const enable = (adminId: string) => change(adminId, () => adminCall(() => adminEnableAccount(adminId)));

  const resetTotp = (adminId: string) => change(adminId, () => adminCall(() => adminResetTotp(adminId)));

  /** Returns the one-time temporary password and whether the invite email was queued (ADM-21), or the failure. */
  async function invite(email: string, role: RoleName): Promise<ActionResult<AdminInvite>> {
    const result = await adminCall(() => adminCreateAccount({ email, role }));
    if (result.failure) return result;
    const { account, temporaryPassword, inviteEmailQueued } = result.data;
    accounts.value = [...accounts.value, account];
    return { data: { temporaryPassword, inviteEmailQueued }, failure: null };
  }

  return { accounts, loading, failure, pending, refresh, setRole, disable, enable, resetTotp, invite };
}
