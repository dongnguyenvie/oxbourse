import {
  addCalendarDays,
  AdminMetric,
  calendarDaysBetween,
  type DevicePlatform,
  PermissionKey,
  PRODUCT_TIME_ZONE,
  todayInTimeZone,
} from '@repo/core';
import { adminMetrics } from '~/core/api/__generated__/admin/admin-metrics/admin-metrics';
import type {
  MetricResult as ApiMetricResult,
  MetricSeries as ApiMetricSeries,
  MetricsReport,
} from '~/core/api/__generated__/admin/models';
import { adminCall, useAdminPermissions } from '~/features/admin';
import type { ApiFailure } from '~/core/api/api-errors';
import type { RangePreset } from '../metrics-range';
import { computed, ref } from 'vue';

export type AdminMetricsData = Omit<MetricsReport, 'metrics'> & { metrics: MetricResult[] };
export type MetricResult = Omit<ApiMetricResult, 'series' | 'metric'> & {
  metric: AdminMetric;
  series: MetricSeries[];
};
export type MetricSeries = Omit<ApiMetricSeries, 'points'> & { points: ApiMetricSeries['points'] & {} };

const MAX_RANGE_DAYS = 366;

/** Dashboard order: activity, funnel, engagement, safety, money. */
const METRICS: AdminMetric[] = [
  AdminMetric.DAU,
  AdminMetric.WAU,
  AdminMetric.MAU,
  AdminMetric.SIGN_UPS,
  AdminMetric.ONBOARDING_COMPLETIONS,
  AdminMetric.FIRST_MESSAGES,
  AdminMetric.MESSAGES,
  AdminMetric.REPORTS,
  AdminMetric.BANS,
  AdminMetric.ACTIVE_SUBSCRIPTIONS,
  AdminMetric.REVENUE,
];

/** Metrics dashboard (ADM-44..48): range, platform filter and the metrics report. */
export function useAdminMetrics() {
  const { can } = useAdminPermissions();
  const yesterday = addCalendarDays(todayInTimeZone(PRODUCT_TIME_ZONE), -1);

  const preset = ref<RangePreset>(30);
  const from = ref(addCalendarDays(yesterday, -29));
  const to = ref(yesterday);
  const platform = ref<DevicePlatform | null>(null);

  const data = ref<AdminMetricsData | null>(null);
  const loading = ref(true);
  const busy = ref(false);
  const failure = ref<ApiFailure | null>(null);

  // ADM-44: without `revenue:read` revenue is neither asked for nor shown.
  const metrics = computed(() =>
    METRICS.filter((metric) => metric !== AdminMetric.REVENUE || can(PermissionKey.REVENUE_READ)),
  );

  const rangeValid = computed(() => {
    if (!from.value || !to.value) return false;
    const days = calendarDaysBetween(from.value, to.value) + 1;
    return days >= 1 && days <= MAX_RANGE_DAYS && to.value <= todayInTimeZone(PRODUCT_TIME_ZONE);
  });

  function applyPreset(value: RangePreset) {
    preset.value = value;
    if (value === 'custom') return;
    to.value = yesterday;
    from.value = addCalendarDays(yesterday, -(value - 1));
  }

  async function refresh() {
    if (!rangeValid.value) return;
    busy.value = true;
    const result = await adminCall(() =>
      adminMetrics({
        from: from.value,
        to: to.value,
        metrics: metrics.value,
        ...(platform.value ? { platform: platform.value } : {}),
      }),
    );
    busy.value = false;
    loading.value = false;
    failure.value = result.failure;
    data.value = result.failure
      ? null
      : {
          ...result.data,
          metrics: (result.data.metrics ?? []).map((metric) => ({
            ...metric,
            metric: metric.metric as AdminMetric,
            series: (metric.series ?? []).map((series) => ({ ...series, points: series.points ?? [] })),
          })),
        };
  }

  return {
    preset,
    from,
    to,
    platform,
    data,
    loading,
    busy,
    failure,
    rangeValid,
    maxDate: yesterday,
    applyPreset,
    refresh,
  };
}
