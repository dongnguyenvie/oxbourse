<script setup lang="ts">
import type { ColDef, RowClickedEvent } from 'ag-grid-community';
import { Flag } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { ReportReason, ReportStatus, ModerationPriority } from '@repo/core';
import { useAdminErrorMessage } from '~/features/admin';
import AdminDataGrid from '~/features/admin/components/data-grid.vue';
import { useReportQueue, type ReportQueueRow, useQueueAge } from '~/features/admin-queues';
import { badgeCell, badgeListCell } from '~/features/admin/ag-grid';
import FiltersBar from './filters-bar.vue';
import { computed, onMounted, watch } from 'vue';
import { useHead, useI18n, useRoute, useRouter } from '#imports';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';
import { parseEnum } from '~/shared/utils/parse-enum';

/**
 * Report queue (admin.md Screens, MOD-31, ADM-28): the API's order (auto-hidden
 * targets first), status tabs with counts, a reason filter. The filters live in
 * the URL so the report page's Next keeps them. The view reads and writes the
 * query itself.
 */
const { t } = useI18n();
const route = useRoute();
const router = useRouter();
const errorMessage = useAdminErrorMessage();
const age = useQueueAge();

useHead({ title: () => t('admin.queues.report.title') });

/** The tabs after Open; Open itself is `status: null`. */
const CLOSED_STATUSES = [ReportStatus.ACTIONED, ReportStatus.DISMISSED];

const { filters, rows, counts, loading, busy, failure, pages, search, goTo } = useReportQueue({
  status: parseEnum(route.query.status, CLOSED_STATUSES),
  reason: parseEnum(route.query.reason, ReportReason),
});

watch(
  () => [filters.status, filters.reason],
  () => {
    void router.replace({
      query: { status: filters.status ?? undefined, reason: filters.reason ?? undefined },
    });
    void search();
  },
);
onMounted(search);

const columnDefs = computed<ColDef<ReportQueueRow>[]>(() => [
  {
    headerName: t('admin.queues.report.columns.target'),
    valueGetter: ({ data }) => data?.targetFirstName ?? t('admin.detail.noName'),
    flex: 1,
    minWidth: 130,
  },
  {
    headerName: t('admin.queues.report.columns.signals'),
    cellRenderer: badgeListCell<ReportQueueRow>((row) => [
      ...(row.targetAutoHidden ? [t('admin.queues.report.autoHidden')] : []),
      ...(row.priority === ModerationPriority.URGENT ? [t('admin.queues.report.urgent')] : []),
      ...(row.lowTrust ? [t('admin.queues.report.lowTrust')] : []),
    ]),
    flex: 1,
    minWidth: 180,
  },
  {
    headerName: t('admin.queues.report.columns.reasons'),
    valueGetter: ({ data }) => data?.reasons?.map((key) => t(`safety.reasons.${key}`)).join(', ') ?? '',
    flex: 1.6,
    minWidth: 200,
  },
  {
    headerName: t('admin.queues.report.columns.openAgainst'),
    valueGetter: ({ data }) => data?.targetOpenReports ?? 0,
    width: 120,
    cellClass: 'tabular-nums',
  },
  {
    headerName: t('admin.queues.report.columns.status'),
    cellRenderer: badgeCell<ReportQueueRow>((row) => ({
      label: t(`admin.queues.reportStatus.${row.status}`),
      variant: 'soft',
      tone:
        row.status === ReportStatus.ACTIONED
          ? 'success'
          : row.status === ReportStatus.DISMISSED
            ? 'muted'
            : row.targetAutoHidden
              ? 'danger'
              : 'warning',
    })),
    width: 130,
  },
  {
    headerName: t('admin.queues.report.columns.age'),
    valueGetter: ({ data }) => age(data?.createdAt),
    width: 140,
  },
  {
    headerName: t('admin.queues.report.columns.claim'),
    valueGetter: ({ data }) =>
      data?.claim ? t('admin.queues.claim.heldBy', { name: data.claim.moderatorName }) : '',
    flex: 1,
    minWidth: 160,
    cellClass: 'text-muted-foreground',
  },
]);

function open(event: RowClickedEvent<ReportQueueRow>) {
  if (event.data)
    void router.push({
      path: ROUTES.admin.reportDetail(event.data.id),
      query: { reason: filters.reason ?? undefined },
    });
}
</script>

<template>
  <section class="w-full space-y-4">
    <h1 class="text-2xl font-extrabold">{{ $t('admin.queues.report.title') }}</h1>

    <FiltersBar v-model:status="filters.status" v-model:reason="filters.reason" :counts="counts" />

    <AdminDataGrid
      :loading="loading"
      :busy="busy"
      :error="errorMessage(failure)"
      :row-data="rows"
      :column-defs="columnDefs"
      :get-row-id="({ data }) => data.id"
      :empty-text="$t('admin.queues.report.empty')"
      row-class="cursor-pointer"
      @row-clicked="open"
    >
      <template #empty-icon><Flag class="size-8 text-muted-foreground" /></template>
      <template #footer>
        <SharedPaginationControls
          :page="pages.page.value"
          :page-count="pages.pageCount.value"
          :disabled="busy"
          :next-disabled="!pages.hasNext.value || busy"
          @update:page="goTo"
        />
      </template>
    </AdminDataGrid>
  </section>
</template>
