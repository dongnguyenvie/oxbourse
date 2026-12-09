<script setup lang="ts">
import { PermissionKey } from '@repo/core';
import { Ban, Plus } from 'lucide-vue-next';
import { useAdminErrorMessage, useAdminPermissions } from '~/features/admin';
import { useBanList, type BanEntryRow } from '~/features/admin-ban-list';
import AddDialog from './add-dialog.vue';
import BanTable from './ban-table.vue';
import RemoveDialog from './remove-dialog.vue';
import { computed, onMounted, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedEmptyState from '~/shared/components/empty-state.vue';
import SharedFormError from '~/shared/components/form-error.vue';
import SharedLoadError from '~/shared/components/load-error.vue';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Button } from '~/shared/ui/button';

/**
 * Ban list (admin.md Screens, moderation.md MOD-21..23, `ban_list:read`): hash prefix, type,
 * reason, acting admin and date, newest first. Add by raw value and remove with a note need
 * `ban_list:write`; the raw value is hashed by the API and never shown again.
 */
const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const { can } = useAdminPermissions();
const canWrite = computed(() => can(PermissionKey.BAN_LIST_WRITE));

useHead({ title: () => t('admin.banList.title') });

const { rows, loading, busy, saving, failure, pages, refresh, goTo, add, remove } = useBanList();
onMounted(refresh);

const addOpen = ref(false);

function openAdd() {
  failure.value = null;
  addOpen.value = true;
}

async function submitAdd(form: Parameters<typeof add>[0]) {
  if (!(await add(form))) {
    addOpen.value = false;
    pushAlert(t('admin.banList.added'), { status: 'success' });
  }
}

const removing = ref<BanEntryRow | null>(null);
const removeOpen = computed({
  get: () => removing.value !== null,
  set: (value: boolean) => {
    if (!value) removing.value = null;
  },
});

function openRemove(row: BanEntryRow) {
  failure.value = null;
  removing.value = row;
}

async function submitRemove(note: string) {
  if (!removing.value) return;
  if (!(await remove(removing.value, note))) {
    removing.value = null;
    pushAlert(t('admin.banList.removed'), { status: 'success' });
  }
}
</script>

<template>
  <section class="w-full space-y-4">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <h1 class="text-2xl font-extrabold">{{ $t('admin.banList.title') }}</h1>
      <Button v-if="canWrite" @click="openAdd"><Plus class="size-4" />{{ $t('admin.banList.add') }}</Button>
    </div>

    <SharedFormError
      v-if="failure && rows.length && !addOpen && !removeOpen"
      :message="errorMessage(failure)"
    />

    <SharedSpinner v-if="loading" pane />
    <SharedLoadError
      v-else-if="failure && !rows.length"
      :message="errorMessage(failure) ?? undefined"
      @retry="refresh"
    />
    <SharedEmptyState
      v-else-if="!rows.length"
      :icon="Ban"
      :title="$t('admin.banList.emptyTitle')"
      :description="$t('admin.banList.emptyBody')"
    />

    <BanTable
      v-else
      :rows="rows"
      :busy="busy"
      :can-write="canWrite"
      :pages="pages"
      @remove="openRemove"
      @page="goTo"
    />

    <AddDialog v-model:open="addOpen" :saving="saving" :failure="failure" @submit="submitAdd" />
    <RemoveDialog
      v-model:open="removeOpen"
      :row="removing"
      :saving="saving"
      :failure="failure"
      @submit="submitRemove"
    />
  </section>
</template>
