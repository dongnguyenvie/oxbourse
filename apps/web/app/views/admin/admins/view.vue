<script setup lang="ts">
import { UserPlus } from 'lucide-vue-next';
import type { RoleName } from '@repo/core';
import { useAdminErrorMessage, useAdminSessionStore, AdminConfirmDialog } from '~/features/admin';
import { useAdminAccounts, type AdminAccountRow, AdminAccountsInviteDialog } from '~/features/admin-accounts';
import AccountsTable from './accounts-table.vue';
import { computed, onMounted, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import { pushAlert } from '~/core/shell/alerts-store';
import { Alert, AlertDescription } from '~/shared/ui/alert';
import { Button } from '~/shared/ui/button';

/**
 * Admin accounts (admin.md Admin accounts, `admin:write`): list, invite,
 * change role, disable / enable, reset TOTP. Your own row has no controls
 * (ADM-16); `LAST_ADMIN` and `SELF_CHANGE` from the API are shown as errors.
 */
const { t } = useI18n();
const store = useAdminSessionStore();
const errorMessage = useAdminErrorMessage();
const { accounts, loading, failure, pending, refresh, setRole, disable, enable, resetTotp, invite } =
  useAdminAccounts();

useHead({ title: () => t('admin.accounts.title') });
onMounted(refresh);

const inviteOpen = ref(false);

type Confirmable = 'disable' | 'resetTotp';
const confirming = ref<{ kind: Confirmable; account: AdminAccountRow } | null>(null);
const confirmOpen = computed({
  get: () => confirming.value !== null,
  set: (value: boolean) => {
    if (!value) confirming.value = null;
  },
});

async function runConfirmed() {
  if (!confirming.value) return;
  const { kind, account } = confirming.value;
  const failed = kind === 'disable' ? await disable(account.id) : await resetTotp(account.id);
  confirming.value = null;
  if (!failed) pushAlert(t(`admin.accounts.${kind}.done`, { email: account.email }), { status: 'success' });
}

async function changeRole(account: AdminAccountRow, role: RoleName) {
  if (role === account.role) return;
  if (!(await setRole(account.id, role)))
    pushAlert(t('admin.accounts.roleChanged', { email: account.email }), { status: 'success' });
}

async function reenable(account: AdminAccountRow) {
  if (!(await enable(account.id)))
    pushAlert(t('admin.accounts.enable.done', { email: account.email }), { status: 'success' });
}
</script>

<template>
  <section class="w-full space-y-4">
    <div class="flex items-center justify-between gap-4">
      <h1 class="text-2xl font-extrabold">{{ $t('admin.accounts.title') }}</h1>
      <Button @click="inviteOpen = true"
        ><UserPlus class="size-4" /> {{ $t('admin.accounts.invite.button') }}</Button
      >
    </div>

    <Alert v-if="failure" variant="destructive">
      <AlertDescription>{{ errorMessage(failure) }}</AlertDescription>
    </Alert>

    <AccountsTable
      :accounts="accounts"
      :loading="loading"
      :pending="pending"
      :self-id="store.admin?.id"
      @change-role="changeRole"
      @reset-totp="(account) => (confirming = { kind: 'resetTotp', account })"
      @disable="(account) => (confirming = { kind: 'disable', account })"
      @enable="reenable"
    />

    <AdminAccountsInviteDialog v-model:open="inviteOpen" :invite="invite" />
    <AdminConfirmDialog
      v-model:open="confirmOpen"
      :title="confirming ? $t(`admin.accounts.${confirming.kind}.title`) : ''"
      :body="
        confirming ? $t(`admin.accounts.${confirming.kind}.body`, { email: confirming.account.email }) : ''
      "
      :confirm-label="confirming ? $t(`admin.accounts.${confirming.kind}.button`) : ''"
      destructive
      :busy="pending !== null"
      @confirm="runConfirmed"
    />
  </section>
</template>
