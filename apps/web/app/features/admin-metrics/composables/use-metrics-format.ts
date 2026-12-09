import type { AdminMetric } from '@repo/core';
import type { MetricSeries } from './use-admin-metrics';
import { computed } from 'vue';
import { useI18n } from '#imports';
import { useFormat } from '~/shared/composables/use-format';

/** Labels and number formats of the dashboard, in the admin's UI language. */
export function useMetricsFormat() {
  const { t, locale } = useI18n();
  const integer = computed(() => new Intl.NumberFormat(locale.value, { maximumFractionDigits: 0 }));
  const percent = computed(
    () =>
      new Intl.NumberFormat(locale.value, {
        style: 'percent',
        maximumFractionDigits: 1,
        signDisplay: 'exceptZero',
      }),
  );
  const fmt = useFormat();

  const formatValue = (value: number) => integer.value.format(value);
  const formatMoney = (value: number, currency: string) => {
    try {
      return new Intl.NumberFormat(locale.value, {
        style: 'currency',
        currency,
        maximumFractionDigits: 2,
      }).format(value);
    } catch {
      // An ISO code Intl does not know: the plain number and the code.
      return `${integer.value.format(value)} ${currency}`;
    }
  };
  const formatChange = (ratio: number) => percent.value.format(ratio);
  /** A business day `YYYY-MM-DD` as "3 Oct"; parsed at UTC so the day never shifts. */
  const formatDay = (date: string) =>
    fmt.calendarDate(`${date}T00:00:00Z`, { day: 'numeric', month: 'short' });

  /** "iOS", "Gold", "App Store · VND"; the total reads as the metric's own name. */
  function seriesLabel(metric: AdminMetric, series: MetricSeries): string {
    const dimensions = (series.dimensions ?? {}) as Record<string, string>;
    if (dimensions.platform) return t(`admin.metrics.platforms.${dimensions.platform}`);
    if (dimensions.plan) return t(`admin.tier.${dimensions.plan}`);
    if (dimensions.store) return `${t(`admin.metrics.stores.${dimensions.store}`)} · ${dimensions.currency}`;
    return t(`admin.metrics.names.${metric}`);
  }

  return { formatValue, formatMoney, formatChange, formatDay, seriesLabel };
}
