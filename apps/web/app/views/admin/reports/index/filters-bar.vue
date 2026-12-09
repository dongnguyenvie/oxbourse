<script setup lang="ts">
import { ReportReason, ReportStatus } from '@repo/core';
import { openReportCount, statusCount, type QueueCounts } from '~/features/admin-queues';
import { computed } from 'vue';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Tabs, TabsList, TabsTrigger } from '~/shared/ui/tabs';
import { parseEnum } from '~/shared/utils/parse-enum';

/** Status tabs with counts (Open, Actioned, Dismissed) and the reason filter (MOD-31). */
defineProps<{ counts: QueueCounts | null }>();
const status = defineModel<ReportStatus | null>('status', { required: true });
const reasonFilter = defineModel<ReportReason | null>('reason', { required: true });

const OPEN = 'open';
const ALL = 'all';
const STATUS_TABS = [OPEN, ReportStatus.ACTIONED, ReportStatus.DISMISSED] as const;
/** The tabs after Open; Open itself is `status: null`. */
const CLOSED_STATUSES = [ReportStatus.ACTIONED, ReportStatus.DISMISSED];

const statusTab = computed({
  get: () => status.value ?? OPEN,
  set: (value: string) => (status.value = parseEnum(value, CLOSED_STATUSES)),
});
const reason = computed({
  get: () => reasonFilter.value ?? ALL,
  set: (value: string) => (reasonFilter.value = parseEnum(value, ReportReason)),
});
</script>

<template>
  <div class="flex flex-wrap items-center gap-3">
    <Tabs v-model="statusTab">
      <TabsList>
        <TabsTrigger v-for="tab in STATUS_TABS" :key="tab" :value="tab">
          {{ $t(`admin.queues.report.tabs.${tab}`) }}
          <span class="ml-1 tabular-nums text-muted-foreground">{{
            tab === OPEN ? openReportCount(counts) : statusCount(counts, tab)
          }}</span>
        </TabsTrigger>
      </TabsList>
    </Tabs>
    <Select v-model="reason">
      <SelectTrigger class="w-64" :aria-label="$t('admin.queues.report.columns.reasons')"
        ><SelectValue
      /></SelectTrigger>
      <SelectContent>
        <SelectItem :value="ALL">{{ $t('admin.queues.report.allReasons') }}</SelectItem>
        <SelectItem v-for="value in Object.values(ReportReason)" :key="value" :value="value">
          {{ $t(`safety.reasons.${value}`) }}
        </SelectItem>
      </SelectContent>
    </Select>
    <span v-if="counts?.autoHidden" class="text-sm text-muted-foreground">
      {{ $t('admin.queues.report.autoHiddenCount', { count: counts.autoHidden }) }}
    </span>
  </div>
</template>
