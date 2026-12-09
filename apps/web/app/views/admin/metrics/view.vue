<script setup lang="ts">
import { calendarDateRange } from '@repo/core';
import { Download } from 'lucide-vue-next';
import { DevicePlatform } from '@repo/core';
import { useAdminErrorMessage } from '~/features/admin';
import {
  useAdminMetrics,
  RANGE_PRESETS,
  type RangePreset,
  downloadCsv,
  metricsCsv,
  AdminMetricsMetricCard,
} from '~/features/admin-metrics';
import { computed, onMounted, watch } from 'vue';
import { useHead, useI18n } from '#imports';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Alert, AlertDescription } from '~/shared/ui/alert';
import { Button } from '~/shared/ui/button';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';

/** Metrics dashboard (ADM-40..48, `metrics:read`): KPI tiles with change vs previous period, a chart per metric, CSV. */
const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const {
  preset,
  from,
  to,
  platform,
  data,
  loading,
  busy,
  failure,
  rangeValid,
  maxDate,
  applyPreset,
  refresh,
} = useAdminMetrics();

useHead({ title: () => t('admin.metrics.title') });

const ALL = 'all';
const platformValue = computed({
  get: () => platform.value ?? ALL,
  set: (value: string) => (platform.value = value === ALL ? null : (value as DevicePlatform)),
});
const presetValue = computed({
  get: () => String(preset.value),
  set: (value: string) => applyPreset(value === 'custom' ? 'custom' : (Number(value) as RangePreset)),
});

watch([from, to, platform], () => void refresh());
onMounted(refresh);

const dates = computed(() => (data.value ? calendarDateRange(data.value.from, data.value.to) : []));

function exportCsv() {
  if (!data.value) return;
  downloadCsv(`go-ts-boilerplate-metrics-${data.value.from}-${data.value.to}.csv`, metricsCsv(data.value));
}
</script>

<template>
  <section class="w-full space-y-4">
    <div class="flex flex-wrap items-end justify-between gap-3">
      <div>
        <h1 class="text-2xl font-extrabold">{{ $t('admin.metrics.title') }}</h1>
        <p class="text-sm text-muted-foreground">{{ $t('admin.metrics.timeZoneNote') }}</p>
      </div>
      <Button variant="outline" :disabled="!data || busy" @click="exportCsv">
        <Download class="size-4" />
        {{ $t('admin.metrics.exportCsv') }}
      </Button>
    </div>

    <div class="flex flex-wrap items-center gap-3">
      <Select v-model="presetValue">
        <SelectTrigger class="w-44" :aria-label="$t('admin.metrics.range')"><SelectValue /></SelectTrigger>
        <SelectContent>
          <SelectItem v-for="days in RANGE_PRESETS" :key="days" :value="String(days)">
            {{ $t('admin.metrics.lastDays', { count: days }) }}
          </SelectItem>
          <SelectItem value="custom">{{ $t('admin.metrics.custom') }}</SelectItem>
        </SelectContent>
      </Select>
      <template v-if="preset === 'custom'">
        <Label class="flex items-center gap-2 text-sm font-normal">
          {{ $t('admin.metrics.from') }}
          <Input v-model="from" type="date" class="w-40" :max="to || maxDate" />
        </Label>
        <Label class="flex items-center gap-2 text-sm font-normal">
          {{ $t('admin.metrics.to') }}
          <Input v-model="to" type="date" class="w-40" :min="from" :max="maxDate" />
        </Label>
      </template>
      <Select v-model="platformValue">
        <SelectTrigger class="w-40" :aria-label="$t('admin.metrics.platform')"><SelectValue /></SelectTrigger>
        <SelectContent>
          <SelectItem :value="ALL">{{ $t('admin.metrics.allPlatforms') }}</SelectItem>
          <SelectItem v-for="value in Object.values(DevicePlatform)" :key="value" :value="value">
            {{ $t(`admin.metrics.platforms.${value}`) }}
          </SelectItem>
        </SelectContent>
      </Select>
      <SharedSpinner v-if="busy && !loading" class="text-muted-foreground" />
    </div>

    <Alert v-if="!rangeValid" variant="destructive">
      <AlertDescription>{{ $t('admin.metrics.invalidRange') }}</AlertDescription>
    </Alert>
    <Alert v-else-if="failure" variant="destructive">
      <AlertDescription>{{ errorMessage(failure) }}</AlertDescription>
    </Alert>

    <SharedSpinner v-if="loading" pane />
    <template v-else-if="data">
      <div class="grid gap-4 md:grid-cols-2 xl:grid-cols-3" :class="{ 'opacity-60': busy }">
        <AdminMetricsMetricCard
          v-for="result in data.metrics"
          :key="result.metric"
          :result="result"
          :dates="dates"
          :platform-filtered="platform !== null"
        />
      </div>
      <p class="text-xs text-muted-foreground">{{ $t('admin.metrics.latestDayNote') }}</p>
    </template>
  </section>
</template>
