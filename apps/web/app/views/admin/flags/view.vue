<script setup lang="ts">
import { PermissionKey } from '@repo/core';
import { ShieldAlert } from 'lucide-vue-next';
import { UserFlagType } from '@repo/core';
import { useAdminErrorMessage, useAdminPermissions } from '~/features/admin';
import { useFlagQueue, type FlagQueueRow } from '~/features/admin-queues';
import DismissDialog from './dismiss-dialog.vue';
import FlagsTable from './flags-table.vue';
import { computed, onMounted, ref, watch } from 'vue';
import { useHead, useI18n, useRoute, useRouter } from '#imports';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedEmptyState from '~/shared/components/empty-state.vue';
import SharedLoadError from '~/shared/components/load-error.vue';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Tabs, TabsList, TabsTrigger } from '~/shared/ui/tabs';
import { parseEnum } from '~/shared/utils/parse-enum';

/**
 * Flags queue (admin.md Screens, MOD-39, ADM-33): unresolved automatic flags,
 * urgent first, filtered by type in the URL. Dismiss closes one flag (and lifts
 * an auto-hide); sanctions happen on the member's page.
 */
const { t } = useI18n();
const route = useRoute();
const router = useRouter();
const errorMessage = useAdminErrorMessage();
const { can } = useAdminPermissions();

useHead({ title: () => t('admin.queues.flags.title') });

const ALL = 'all';
const TYPES = Object.values(UserFlagType);
const { type, rows, loading, busy, failure, pages, refresh, goTo, dismiss } = useFlagQueue(
  parseEnum(route.query.type, UserFlagType),
);

const typeTab = computed({
  get: () => type.value ?? ALL,
  set: (value: string) => (type.value = parseEnum(value, UserFlagType)),
});

watch(type, () => {
  void router.replace({ query: { type: type.value ?? undefined } });
  void refresh();
});
onMounted(refresh);

const confirming = ref<FlagQueueRow | null>(null);
const confirmOpen = computed({
  get: () => !!confirming.value,
  set: (value: boolean) => {
    if (!value) confirming.value = null;
  },
});
const saving = ref(false);

async function confirmDismiss() {
  const flag = confirming.value;
  if (!flag) return;
  saving.value = true;
  const dismissFailure = await dismiss(flag.id);
  saving.value = false;
  confirming.value = null;
  if (dismissFailure) pushAlert(errorMessage(dismissFailure) ?? '', { status: 'error' });
  else pushAlert(t('admin.queues.flags.dismissed'), { status: 'success' });
}
</script>

<template>
  <section class="w-full space-y-4">
    <h1 class="text-2xl font-extrabold">{{ $t('admin.queues.flags.title') }}</h1>

    <Tabs v-model="typeTab">
      <TabsList class="flex-wrap">
        <TabsTrigger :value="ALL">{{ $t('admin.queues.flags.all') }}</TabsTrigger>
        <TabsTrigger v-for="value in TYPES" :key="value" :value="value">{{
          $t(`admin.queues.flagTypes.${value}`)
        }}</TabsTrigger>
      </TabsList>
    </Tabs>

    <SharedSpinner v-if="loading" pane />
    <SharedLoadError v-else-if="failure" :message="errorMessage(failure) ?? undefined" @retry="refresh" />
    <SharedEmptyState v-else-if="!rows.length" :icon="ShieldAlert" :title="$t('admin.queues.flags.empty')" />

    <FlagsTable
      v-else
      :rows="rows"
      :busy="busy"
      :can-review="can(PermissionKey.FLAG_REVIEW)"
      :pages="pages"
      @dismiss="(flag) => (confirming = flag)"
      @page="goTo"
    />

    <DismissDialog v-model:open="confirmOpen" :flag="confirming" :saving="saving" @confirm="confirmDismiss" />
  </section>
</template>
