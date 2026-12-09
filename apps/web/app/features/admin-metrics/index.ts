/**
 * Public API of the `admin-metrics` feature (R4, ENG-458): code outside `features/admin-metrics/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { default as AdminMetricsMetricCard } from './components/metric-card.vue';
export { useAdminMetrics } from './composables/use-admin-metrics';
export { downloadCsv, metricsCsv } from './metrics-format';
export { RANGE_PRESETS } from './metrics-range';
export type { RangePreset } from './metrics-range';
