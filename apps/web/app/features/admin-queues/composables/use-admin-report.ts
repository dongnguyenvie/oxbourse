import { adminReport } from '~/core/api/__generated__/admin/admin-moderation/admin-moderation';
import type { ReportDetail } from '~/core/api/__generated__/admin/models';
import { adminCall } from '~/features/admin';
import type { ApiFailure } from '~/core/api/api-errors';
import { type MaybeRefOrGetter, ref, toValue, watch } from 'vue';

export type AdminReportDetail = ReportDetail;

/** One report with its evidence (MOD-14). Opening it is logged as `evidence_viewed` by the API (MOD-27). */
export function useAdminReport(id: MaybeRefOrGetter<string>) {
  const report = ref<AdminReportDetail | null>(null);
  const loading = ref(true);
  const failure = ref<ApiFailure | null>(null);

  async function refresh() {
    const requested = toValue(id);
    const result = await adminCall(() => adminReport(requested));
    if (requested !== toValue(id)) return;
    loading.value = false;
    failure.value = result.failure;
    if (!result.failure) report.value = result.data.report;
  }

  watch(
    () => toValue(id),
    () => {
      loading.value = true;
      report.value = null;
      void refresh();
    },
    { immediate: true },
  );

  return { report, loading, failure, refresh };
}
