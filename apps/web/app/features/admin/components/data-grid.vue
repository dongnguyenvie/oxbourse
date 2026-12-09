<script setup lang="ts" generic="T">
import { AgGridVue } from 'ag-grid-vue3';
import type { ColDef } from 'ag-grid-community';
import { adminGridTheme, registerAdminGridModules } from '../ag-grid';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Card, CardContent } from '~/shared/ui/card';

/**
 * The one mount recipe for an admin data table: card shell, loading spinner,
 * empty state, and an AG Grid. Five tables carried this exact 12-line block
 * each — the theme, the module registration, the sizing and the fixed grid
 * props now live here once.
 *
 * Grid events and any extra AgGridVue props fall through via `v-bind="$attrs"`
 * (`cell-clicked`, `get-row-height`, …), so tables keep their behaviour
 * without this wrapper growing a prop per feature.
 *
 * Sizing: `autoHeight` (default) fits the grid to its actual row count via
 * `domLayout: 'autoHeight'`: a fixed `calc(100vh - 300px)` box around six rows
 * leaves the rest of the screen as dead white space. `autoHeight: false` opts
 * into that fixed, internally-scrolling viewport (`.admin-grid-viewport`) for
 * a paginated table expected to fill the screen, such as the audit log.
 */
registerAdminGridModules();

defineOptions({ inheritAttrs: false });

withDefaults(
  defineProps<{
    /** First load only — swaps the whole grid for a spinner. */
    loading: boolean;
    rowData: T[];
    columnDefs: ColDef<T>[];
    getRowId: (params: { data: T }) => string;
    rowHeight?: number;
    emptyText?: string;
    autoHeight?: boolean;
    /**
     * A refetch over rows that are already on screen (page change, filter
     * change). Dims instead of blanking: swapping the grid for a spinner
     * under the user's cursor read as jank.
     */
    busy?: boolean;
    /** Load failure. Without it an empty grid reads as "nothing here". */
    error?: string | null;
  }>(),
  { rowHeight: 44, autoHeight: true, busy: false, error: null },
);
</script>

<template>
  <!-- `Card`'s own default is `py-6` — a vertical pad this shell never wants,
       since `CardContent` below is already `p-0` for exactly this reason.
       Left on, it added a slab of empty space above and below the grid,
       stacking with the .admin-grid-viewport fix into what still read as
       "too much padding" even once the grid itself fit its rows. -->
  <Card class="py-0">
    <CardContent class="p-0">
      <!-- Row count and rows-per-page live above the grid; pagination below. -->
      <div v-if="$slots.header" class="flex items-center justify-between border-b px-4 py-3">
        <slot name="header" />
      </div>

      <p v-if="error" class="border-b bg-destructive/5 px-4 py-3 text-sm text-destructive" role="alert">
        {{ error }}
      </p>

      <SharedSpinner v-if="loading" pane />

      <div v-else-if="rowData.length === 0" class="flex flex-col items-center gap-2 py-16 text-center">
        <!-- Each table names its own emptiness; the icon slot keeps identity. -->
        <slot name="empty-icon" />
        <p class="text-sm text-muted-foreground">{{ emptyText ?? $t('common.empty') }}</p>
        <slot name="empty-action" />
      </div>

      <div
        v-else
        :class="[autoHeight ? undefined : 'admin-grid-viewport', { 'opacity-50 transition-opacity': busy }]"
      >
        <AgGridVue
          :class="autoHeight ? 'w-full' : 'h-full w-full'"
          :theme="adminGridTheme"
          :dom-layout="autoHeight ? 'autoHeight' : undefined"
          :column-defs="columnDefs"
          :row-data="rowData"
          :get-row-id="getRowId"
          :row-height="rowHeight"
          :tooltip-show-delay="300"
          v-bind="$attrs"
        />
      </div>

      <div v-if="$slots.footer" class="border-t px-4 py-3">
        <slot name="footer" />
      </div>
    </CardContent>
  </Card>
</template>
