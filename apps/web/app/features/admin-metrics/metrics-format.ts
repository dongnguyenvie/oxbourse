import { AdminMetric } from '@repo/core';
import type { AdminMetricsData } from './composables/use-admin-metrics';

/** ADM-47: for these a rise is bad news, so up reads red. */
export const HIGHER_IS_WORSE: readonly AdminMetric[] = [AdminMetric.REPORTS, AdminMetric.BANS];

/** ADM-46: relative change, or null when there is nothing to compare with ("New"). */
export function changeRatio(value: number, previous: number): number | null {
  if (previous === 0) return value === 0 ? 0 : null;
  return (value - previous) / previous;
}

/** ADM-48: one row per day and metric dimension, as on screen. */
export function metricsCsv(data: AdminMetricsData): string {
  const lines = ['date,metric,dimension,value'];
  for (const result of data.metrics) {
    for (const series of result.series) {
      for (const point of series.points) {
        lines.push(
          [point.date, result.metric, series.dimensionKey || 'total', String(point.value)].join(','),
        );
      }
    }
  }
  return `${lines.join('\n')}\n`;
}

export function downloadCsv(fileName: string, content: string) {
  const url = URL.createObjectURL(new Blob([content], { type: 'text/csv;charset=utf-8' }));
  const link = document.createElement('a');
  link.href = url;
  link.download = fileName;
  link.click();
  URL.revokeObjectURL(url);
}
