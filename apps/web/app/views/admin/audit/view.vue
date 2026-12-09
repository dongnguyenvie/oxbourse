<script setup lang="ts">
import type { ColDef, RowClickedEvent } from 'ag-grid-community';
import { ScrollText } from 'lucide-vue-next';
import { useAuditActionLabel, useAuditLog, type AuditLogRow } from '~/features/admin-audit';
import { useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import AdminDataGrid from '~/features/admin/components/data-grid.vue';
import DetailSheet from './detail-sheet.vue';
import FiltersBar from './filters-bar.vue';
import { computed, onMounted, ref, watch } from 'vue';
import { useHead, useI18n } from '#imports';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';

/** Audit log (admin.md Audit log, `audit:read`): filter by actor, target, action and date range; a row opens its before / after. */
const props = withDefaults(defineProps<{ target?: string; actor?: string }>(), { target: '', actor: '' });

const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const { formatDateTime } = useAdminFormat();
const actionLabel = useAuditActionLabel();
const { filters, rows, loading, busy, failure, pages, search, goTo } = useAuditLog({
  targetUserId: props.target,
  actorId: props.actor,
});

useHead({ title: () => t('admin.audit.title') });

watch(
  () => [filters.action, filters.from, filters.to],
  () => void search(),
);
onMounted(search);

function clear() {
  Object.assign(filters, { actorId: '', targetUserId: '', action: null, from: '', to: '' });
  void search();
}

const columnDefs = computed<ColDef<AuditLogRow>[]>(() => [
  {
    headerName: t('admin.audit.columns.date'),
    valueGetter: ({ data }) => formatDateTime(data?.createdAt),
    width: 180,
  },
  {
    headerName: t('admin.audit.columns.action'),
    valueGetter: ({ data }) => (data ? actionLabel(data.action) : ''),
    width: 220,
  },
  {
    headerName: t('admin.audit.columns.actor'),
    valueGetter: ({ data }) => data?.actorEmail ?? data?.actorId ?? t('admin.audit.system'),
    flex: 1,
    minWidth: 180,
  },
  {
    headerName: t('admin.audit.columns.entity'),
    valueGetter: ({ data }) => (data ? [data.entityType, data.entityId].filter(Boolean).join(' · ') : ''),
    cellClass: 'font-mono text-muted-foreground',
    flex: 1,
    minWidth: 200,
  },
  {
    headerName: t('admin.audit.columns.target'),
    valueGetter: ({ data }) => data?.targetUserId ?? '—',
    cellClass: 'font-mono text-muted-foreground',
    flex: 1,
    minWidth: 200,
  },
]);

const selected = ref<AuditLogRow | null>(null);
const sheetOpen = computed({
  get: () => selected.value !== null,
  set: (value: boolean) => {
    if (!value) selected.value = null;
  },
});
function open(event: RowClickedEvent<AuditLogRow>) {
  selected.value = event.data ?? null;
}
</script>

<template>
  <section class="w-full space-y-4">
    <h1 class="text-2xl font-extrabold">{{ $t('admin.audit.title') }}</h1>

    <FiltersBar v-model:filters="filters" @search="search" @clear="clear" />

    <AdminDataGrid
      :loading="loading"
      :busy="busy"
      :error="errorMessage(failure)"
      :row-data="rows"
      :column-defs="columnDefs"
      :get-row-id="({ data }) => data.id"
      :empty-text="$t('admin.audit.empty')"
      row-class="cursor-pointer"
      @row-clicked="open"
    >
      <template #empty-icon><ScrollText class="size-8 text-muted-foreground" /></template>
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

    <DetailSheet v-model:open="sheetOpen" :selected="selected" />
  </section>
</template>
