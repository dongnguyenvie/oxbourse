<script setup lang="ts">
import { Check, RotateCcw } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { AppealDecision, AppealStatus } from '@repo/core';
import { useAdminFormat } from '~/features/admin';
import { type AppealQueueRow, useQueueAge } from '~/features/admin-queues';
import { useI18n } from '#imports';
import { NuxtLink } from '#components';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';

/** One appeal: the member's message, the original action, the reports against them, and the uphold / overturn buttons. */
defineProps<{
  row: AppealQueueRow;
  busy: boolean;
  saving: boolean;
  canResolve: boolean;
  canOverturn: boolean;
}>();
defineEmits<{ decide: [decision: AppealDecision] }>();

const { t, te } = useI18n();
const age = useQueueAge();
const { formatDateTime } = useAdminFormat();
const reasonLabel = (reason: string) =>
  te(`admin.reasons.${reason}`) ? t(`admin.reasons.${reason}`) : reason;
</script>

<template>
  <Card class="gap-4 p-4" :class="{ 'opacity-60': busy }">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <p class="flex flex-wrap items-center gap-x-2 text-sm">
        <NuxtLink
          :to="ROUTES.admin.userDetail(row.userId)"
          class="font-semibold underline-offset-2 hover:underline"
        >
          {{ row.userName ?? row.userId }}
        </NuxtLink>
        <span class="text-muted-foreground">· {{ age(row.createdAt) }}</span>
        <span class="text-muted-foreground">· {{ row.locale.toUpperCase() }}</span>
      </p>
      <div class="flex flex-wrap gap-1">
        <Badge variant="secondary">{{ $t(`admin.queues.appeal.type.${row.action.type}`) }}</Badge>
        <Badge v-if="row.userStatus" variant="outline">{{ row.userStatus }}</Badge>
        <Badge v-if="row.status !== AppealStatus.PENDING" variant="soft" tone="muted">{{
          $t(`admin.queues.appeal.status.${row.status}`)
        }}</Badge>
      </div>
    </div>

    <div class="space-y-1">
      <p class="text-xs font-medium uppercase text-muted-foreground">
        {{ $t('admin.queues.appeal.message') }}
      </p>
      <p class="whitespace-pre-wrap rounded-md bg-muted p-3 text-sm">{{ row.message }}</p>
    </div>

    <div class="grid gap-4 md:grid-cols-2">
      <div class="space-y-1 text-sm">
        <p class="text-xs font-medium uppercase text-muted-foreground">
          {{ $t('admin.queues.appeal.action') }}
        </p>
        <p>
          <span class="font-medium">{{ reasonLabel(row.action.reason) }}</span>
          <span class="text-muted-foreground"> · {{ formatDateTime(row.action.createdAt) }}</span>
        </p>
        <p v-if="row.action.expiresAt" class="text-muted-foreground">
          {{ $t('admin.queues.appeal.until', { date: formatDateTime(row.action.expiresAt) }) }}
        </p>
        <p class="text-muted-foreground">
          {{ $t('admin.queues.appeal.by', { name: row.action.actorName ?? $t('admin.audit.system') }) }}
        </p>
        <p v-if="row.action.note" class="whitespace-pre-wrap rounded-md border p-2">
          {{ row.action.note }}
        </p>
        <p class="text-muted-foreground">
          {{ $t('admin.queues.appeal.banEntries', { count: row.action.banEntries }) }}
        </p>
        <NuxtLink
          v-if="row.action.reportId"
          :to="ROUTES.admin.reportDetail(row.action.reportId)"
          class="text-primary underline-offset-2 hover:underline"
        >
          {{ $t('admin.queues.appeal.sourceReport') }}
        </NuxtLink>
      </div>

      <div class="space-y-1 text-sm">
        <p class="text-xs font-medium uppercase text-muted-foreground">
          {{ $t('admin.queues.appeal.reports', { count: (row.reports ?? []).length }) }}
        </p>
        <p v-if="(row.reports ?? []).length === 0" class="text-muted-foreground">
          {{ $t('admin.detail.none') }}
        </p>
        <ul class="space-y-1">
          <li v-for="report in row.reports" :key="report.id" class="rounded-md border px-2 py-1">
            <NuxtLink
              :to="ROUTES.admin.reportDetail(report.id)"
              class="font-medium underline-offset-2 hover:underline"
            >
              {{ (report.reasons ?? []).map((reason) => $t(`safety.reasons.${reason}`)).join(', ') }}
            </NuxtLink>
            <span class="text-muted-foreground">
              · {{ formatDateTime(report.createdAt) }}
              <template v-if="report.evidenceCount"
                >· {{ $t('admin.queues.appeal.evidence', { count: report.evidenceCount }) }}</template
              >
            </span>
            <p v-if="report.details" class="line-clamp-2 text-muted-foreground">{{ report.details }}</p>
          </li>
        </ul>
      </div>
    </div>

    <div v-if="row.status !== AppealStatus.PENDING" class="space-y-1 text-sm">
      <p class="text-xs font-medium uppercase text-muted-foreground">
        {{ $t('admin.queues.appeal.decisionNote') }}
      </p>
      <p class="whitespace-pre-wrap">{{ row.note }}</p>
      <p v-if="row.decidedAt" class="text-muted-foreground">{{ formatDateTime(row.decidedAt) }}</p>
    </div>

    <div v-else-if="canResolve" class="grid grid-cols-2 gap-2">
      <Button variant="outline" :disabled="saving" @click="$emit('decide', AppealDecision.UPHOLD)">
        <Check class="mr-1 size-4" /> {{ $t('admin.queues.appeal.uphold.button') }}
      </Button>
      <Button :disabled="saving || !canOverturn" @click="$emit('decide', AppealDecision.OVERTURN)">
        <RotateCcw class="mr-1 size-4" /> {{ $t('admin.queues.appeal.overturn.button') }}
      </Button>
    </div>
  </Card>
</template>
