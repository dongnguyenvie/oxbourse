<script setup lang="ts">
import { TrendingDown, TrendingUp } from 'lucide-vue-next';
import { AdminMetric } from '@repo/core';
import type { MetricResult } from '../composables/use-admin-metrics';
import { changeRatio, HIGHER_IS_WORSE } from '../metrics-format';
import { useMetricsFormat } from '../composables/use-metrics-format';
import { computed } from 'vue';
import AdminMetricsLineChart from './line-chart.vue';
import { Badge } from '~/shared/ui/badge';
import { Card, CardContent, CardHeader, CardTitle } from '~/shared/ui/card';

/** One metric: the KPI tile (period value, change vs previous period) over its line chart (ADM-46, ADM-47). */
const props = defineProps<{ result: MetricResult; dates: string[]; platformFiltered: boolean }>();

const { formatValue, formatMoney, formatChange, formatDay, seriesLabel } = useMetricsFormat();

interface Kpi {
  key: string;
  value: string;
  ratio: number | null;
}

const kpis = computed<Kpi[]>(() => {
  const { metric, series } = props.result;
  if (metric === AdminMetric.REVENUE) {
    // Never add currencies together: one figure per currency, summed over stores.
    const byCurrency = new Map<string, { value: number; previous: number }>();
    for (const s of series) {
      const currency = (s.dimensions as Record<string, string>).currency ?? '';
      const entry = byCurrency.get(currency) ?? { value: 0, previous: 0 };
      entry.value += s.value;
      entry.previous += s.previousValue;
      byCurrency.set(currency, entry);
    }
    return [...byCurrency.entries()].map(([currency, entry]) => ({
      key: currency,
      value: formatMoney(entry.value, currency),
      ratio: changeRatio(entry.value, entry.previous),
    }));
  }
  const primary = series.find((s) => s.primary);
  if (!primary) return [];
  return [
    {
      key: primary.dimensionKey,
      value: formatValue(primary.value),
      ratio: changeRatio(primary.value, primary.previousValue),
    },
  ];
});

const lines = computed(() =>
  props.result.series.map((s) => ({
    key: s.dimensionKey || 'total',
    label: seriesLabel(props.result.metric, s),
    values: s.points.map((point) => point.value),
  })),
);

const worseUp = computed(() => HIGHER_IS_WORSE.includes(props.result.metric));
const tone = (ratio: number | null) => {
  if (ratio === null || ratio === 0) return 'text-muted-foreground';
  return ratio > 0 !== worseUp.value ? 'text-success' : 'text-destructive';
};
</script>

<template>
  <Card class="gap-3 py-4 shadow-xs">
    <CardHeader class="space-y-1 px-4">
      <CardTitle class="flex items-center justify-between text-xs font-bold text-muted-foreground">
        {{ $t(`admin.metrics.names.${result.metric}`) }}
        <!-- ADM-45: a platform filter that does not apply to this metric. -->
        <Badge v-if="platformFiltered && !result.platformApplied" variant="outline" class="font-normal">
          {{ $t('admin.metrics.allPlatforms') }}
        </Badge>
      </CardTitle>
      <p class="text-xs text-muted-foreground">{{ $t(`admin.metrics.aggregation.${result.aggregation}`) }}</p>
    </CardHeader>
    <CardContent class="space-y-3 px-4">
      <p v-if="!kpis.length" class="text-26 font-bold tabular-nums">—</p>
      <div v-for="kpi in kpis" :key="kpi.key" class="flex flex-wrap items-baseline gap-x-3">
        <p class="text-26 font-bold leading-tight tracking-tight tabular-nums">{{ kpi.value }}</p>
        <p class="flex items-center gap-1 text-xs font-bold tabular-nums" :class="tone(kpi.ratio)">
          <template v-if="kpi.ratio === null">{{ $t('admin.metrics.new') }}</template>
          <template v-else>
            <TrendingUp v-if="kpi.ratio > 0" class="size-4" />
            <TrendingDown v-else-if="kpi.ratio < 0" class="size-4" />
            {{ formatChange(kpi.ratio) }}
          </template>
          <span class="font-medium text-muted-foreground">{{ $t('admin.metrics.vsPrevious') }}</span>
        </p>
      </div>
      <AdminMetricsLineChart
        :dates="dates"
        :lines="lines"
        :format-value="formatValue"
        :format-day="formatDay"
      />
    </CardContent>
  </Card>
</template>
