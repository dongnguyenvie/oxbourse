<script setup lang="ts">
import { PermissionKey } from '@repo/core';
import { Gavel } from 'lucide-vue-next';
import { AppealDecision, AppealStatus } from '@repo/core';
import { useAdminErrorMessage, useAdminPermissions } from '~/features/admin';
import { useAppealQueue, AdminQueuesAppealDecisionDialog } from '~/features/admin-queues';
import type { ApiFailure } from '~/core/api/api-errors';
import AppealCard from './appeal-card.vue';
import { computed, onMounted, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedEmptyState from '~/shared/components/empty-state.vue';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Alert, AlertDescription } from '~/shared/ui/alert';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';

/**
 * Appeal queue (admin.md Screens, MOD-84..86): the member's message next to the
 * original action (reason, moderator note, who took it), the reports against
 * the member with links to their evidence, and the ban-list entry count.
 * Uphold or overturn with an internal note; overturning runs `restore`.
 */
const { t } = useI18n();
const { can } = useAdminPermissions();
const errorMessage = useAdminErrorMessage();
const { status, rows, loading, busy, failure, pages, refresh, goTo, decide } = useAppealQueue();

useHead({ title: () => t('admin.queues.appeal.title') });

const canResolve = computed(() => can(PermissionKey.REPORT_RESOLVE));
const canOverturn = computed(() => canResolve.value && can(PermissionKey.USER_RESTORE));
const dialogOpen = ref(false);
const decision = ref<AppealDecision>(AppealDecision.UPHOLD);
const target = ref<string | null>(null);
const saving = ref(false);
const decideFailure = ref<ApiFailure | null>(null);

function start(id: string, value: AppealDecision) {
  target.value = id;
  decision.value = value;
  decideFailure.value = null;
  dialogOpen.value = true;
}

async function confirm(note: string) {
  if (!target.value || saving.value) return;
  saving.value = true;
  decideFailure.value = await decide(target.value, decision.value, note);
  saving.value = false;
  if (decideFailure.value) return;
  dialogOpen.value = false;
  pushAlert(
    t(`admin.queues.appeal.${decision.value === AppealDecision.OVERTURN ? 'overturn' : 'uphold'}.done`),
    { status: 'success' },
  );
  if (rows.value.length === 0) void refresh();
}

onMounted(() => void refresh());
</script>

<template>
  <section class="w-full space-y-4">
    <div class="flex flex-wrap items-end justify-between gap-2">
      <div>
        <h1 class="text-2xl font-extrabold">{{ $t('admin.queues.appeal.title') }}</h1>
        <p class="text-sm text-muted-foreground">{{ $t('admin.queues.appeal.intro') }}</p>
      </div>
      <Select v-model="status">
        <SelectTrigger class="w-48" :aria-label="$t('admin.queues.appeal.statusFilter')"
          ><SelectValue
        /></SelectTrigger>
        <SelectContent>
          <SelectItem
            v-for="value in [AppealStatus.PENDING, AppealStatus.UPHELD, AppealStatus.OVERTURNED]"
            :key="value"
            :value="value"
          >
            {{ $t(`admin.queues.appeal.status.${value}`) }}
          </SelectItem>
        </SelectContent>
      </Select>
    </div>

    <SharedSpinner v-if="loading" pane />
    <Alert v-else-if="failure" variant="destructive">
      <AlertDescription>{{ errorMessage(failure) }}</AlertDescription>
    </Alert>
    <SharedEmptyState
      v-else-if="rows.length === 0"
      :icon="Gavel"
      :title="$t('admin.queues.appeal.emptyTitle')"
      :description="$t('admin.queues.appeal.emptyBody')"
    />

    <template v-else>
      <AppealCard
        v-for="row in rows"
        :key="row.id"
        :row="row"
        :busy="busy"
        :saving="saving"
        :can-resolve="canResolve"
        :can-overturn="canOverturn"
        @decide="(value) => start(row.id, value)"
      />

      <SharedPaginationControls
        :page="pages.page.value"
        :page-count="pages.pageCount.value"
        :disabled="busy"
        :next-disabled="!pages.hasNext.value || busy"
        @update:page="goTo"
      />
    </template>

    <AdminQueuesAppealDecisionDialog
      v-model:open="dialogOpen"
      :decision="decision"
      :saving="saving"
      :failure="decideFailure"
      @confirm="confirm"
    />
  </section>
</template>
