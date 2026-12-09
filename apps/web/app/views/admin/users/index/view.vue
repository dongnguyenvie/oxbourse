<script setup lang="ts">
import type { ColDef, RowClickedEvent } from 'ag-grid-community';
import type { MemberStatus } from '@repo/core';
import { useDebounceFn } from '@vueuse/core';
import { Users } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import AdminDataGrid from '~/features/admin/components/data-grid.vue';
import { MEMBER_STATUS_BADGE, useAdminUsers, type AdminUserRow } from '~/features/admin-users';
import { badgeCell, badgeListCell } from '~/features/admin/ag-grid';
import FiltersBar from './filters-bar.vue';
import { computed, onMounted, watch } from 'vue';
import { useHead, useI18n, useRouter } from '#imports';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';

/** Member search (ADM-8..10): id, email, first name, Google/Apple subject or report id; status, tier and flag filters. */
const { t } = useI18n();
const router = useRouter();
const errorMessage = useAdminErrorMessage();
const { formatDate } = useAdminFormat();
const { filters, rows, loading, busy, failure, pages, search, goTo } = useAdminUsers();

useHead({ title: () => t('admin.users.title') });

const searchSoon = useDebounceFn(search, 350);
watch(
  () => filters.query,
  () => void searchSoon(),
);
watch(
  () => [filters.status, filters.tier, filters.flagged, filters.hasOpenReport],
  () => void search(),
);
onMounted(search);

const columnDefs = computed<ColDef<AdminUserRow>[]>(() => [
  {
    headerName: t('admin.users.columns.name'),
    valueGetter: ({ data }) => (data?.deleted ? t('admin.users.deleted') : (data?.firstName ?? '—')),
    flex: 1,
    minWidth: 140,
  },
  {
    headerName: t('admin.users.columns.email'),
    valueGetter: ({ data }) => data?.email ?? '—',
    flex: 1.4,
    minWidth: 180,
  },
  {
    headerName: t('admin.users.columns.status'),
    cellRenderer: badgeCell<AdminUserRow>((row) => ({
      label: t(`admin.memberStatus.${row.status}`),
      ...MEMBER_STATUS_BADGE[row.status as MemberStatus],
    })),
    width: 130,
  },
  {
    headerName: t('admin.users.columns.flags'),
    cellRenderer: badgeListCell<AdminUserRow>((row) => [
      ...(row.hasOpenReport ? [t('admin.users.openReport')] : []),
      ...(row.flagged ? [t('admin.users.flagged')] : []),
    ]),
    flex: 1,
    minWidth: 160,
  },
  {
    headerName: t('admin.users.columns.joined'),
    valueGetter: ({ data }) => formatDate(data?.createdAt),
    width: 140,
  },
  {
    headerName: t('admin.users.columns.id'),
    field: 'id',
    cellClass: 'font-mono text-muted-foreground',
    flex: 1,
    minWidth: 200,
  },
]);

function open(event: RowClickedEvent<AdminUserRow>) {
  if (event.data) void router.push(ROUTES.admin.userDetail(event.data.id));
}
</script>

<template>
  <section class="w-full space-y-4">
    <h1 class="text-2xl font-extrabold">{{ $t('admin.users.title') }}</h1>

    <FiltersBar
      v-model:query="filters.query"
      v-model:status="filters.status"
      v-model:tier="filters.tier"
      v-model:has-open-report="filters.hasOpenReport"
      v-model:flagged="filters.flagged"
    />

    <AdminDataGrid
      :loading="loading"
      :busy="busy"
      :error="errorMessage(failure)"
      :row-data="rows"
      :column-defs="columnDefs"
      :get-row-id="({ data }) => data.id"
      :empty-text="$t('admin.users.empty')"
      row-class="cursor-pointer"
      @row-clicked="open"
    >
      <template #empty-icon><Users class="size-8 text-muted-foreground" /></template>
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
