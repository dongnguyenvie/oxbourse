<script setup lang="ts">
import SharedSpinner from '~/shared/components/spinner.vue';
import { PermissionKey } from '@repo/core';
import { groupDigits, useReconciliationRuns, type AdminReconciliationRun } from '~/features/admin-ledger';
import { useAdminErrorMessage, useAdminFormat, useAdminPermissions } from '~/features/admin';
import type { ApiFailure } from '~/core/api/api-errors';
import { computed, onMounted, ref } from 'vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from '~/shared/ui/sheet';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';

/** Reconciliation runs (LED-50): hourly and staff runs, their drift; a run never corrects a balance. */
const errorMessage = useAdminErrorMessage();
const { formatDateTime, formatEnum } = useAdminFormat();
const { can } = useAdminPermissions();
const runs = useReconciliationRuns();
const { rows, loading, busy, failure, pages, selected, drifts, driftsLoading, driftsFailure } = runs;

const running = ref(false);
const runFailure = ref<ApiFailure | null>(null);
async function runNow() {
  running.value = true;
  runFailure.value = await runs.runNow();
  running.value = false;
}

const tone = (status: string): 'success' | 'danger' | 'muted' =>
  status === 'ok' ? 'success' : status === 'drift' || status === 'failed' ? 'danger' : 'muted';

const sheetOpen = computed({
  get: () => selected.value !== null,
  set: (value: boolean) => {
    if (!value) runs.close();
  },
});
function open(run: AdminReconciliationRun) {
  void runs.open(run);
}

onMounted(runs.refresh);
</script>

<template>
  <div class="space-y-4">
    <div class="flex flex-wrap items-center gap-3">
      <p class="text-sm text-muted-foreground">{{ $t('admin.ledger.reconciliation.hint') }}</p>
      <div class="ml-auto flex gap-2">
        <Button variant="outline" :disabled="busy" @click="runs.refresh">{{
          $t('admin.ledger.refresh')
        }}</Button>
        <Button v-if="can(PermissionKey.EXCHANGE_LEDGER_ADJUST)" :disabled="running" @click="runNow">{{
          $t('admin.ledger.reconciliation.runNow')
        }}</Button>
      </div>
    </div>
    <p v-if="runFailure" class="text-sm text-destructive">{{ errorMessage(runFailure) }}</p>
    <p v-if="failure" class="text-sm text-destructive">{{ errorMessage(failure) }}</p>
    <SharedSpinner v-else-if="loading && rows.length === 0" pane />
    <p v-else-if="!loading && rows.length === 0" class="text-sm text-muted-foreground">
      {{ $t('admin.ledger.reconciliation.empty') }}
    </p>
    <Table v-else :class="busy ? 'opacity-60' : undefined">
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.ledger.columns.date') }}</TableHead>
          <TableHead>{{ $t('admin.ledger.columns.trigger') }}</TableHead>
          <TableHead>{{ $t('admin.ledger.columns.status') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.ledger.columns.drifts') }}</TableHead>
          <TableHead>{{ $t('admin.ledger.columns.finished') }}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        <!-- WEB-73: a row that opens on click is reachable by Tab and opened by Enter or Space -->
        <TableRow
          v-for="r in rows"
          :key="r.id"
          class="cursor-pointer focus-visible:bg-muted focus-visible:outline-none"
          tabindex="0"
          @click="open(r)"
          @keydown.enter.prevent="open(r)"
          @keydown.space.prevent="open(r)"
        >
          <TableCell class="whitespace-nowrap">{{ formatDateTime(r.createdAt) }}</TableCell>
          <TableCell>{{ formatEnum('admin.ledger.enums.trigger', r.trigger) }}</TableCell>
          <TableCell>
            <Badge variant="soft" :tone="tone(r.status)">{{
              formatEnum('admin.ledger.enums.runStatus', r.status)
            }}</Badge>
          </TableCell>
          <TableCell class="text-right num">{{ r.driftCount }}</TableCell>
          <TableCell class="whitespace-nowrap">{{ formatDateTime(r.finishedAt) }}</TableCell>
        </TableRow>
      </TableBody>
    </Table>
    <SharedPaginationControls
      :page="pages.page.value"
      :page-count="pages.pageCount.value"
      :disabled="busy"
      :next-disabled="!pages.hasNext.value || busy"
      @update:page="runs.goTo"
    />

    <Sheet v-model:open="sheetOpen">
      <SheetContent class="w-full overflow-y-auto sm:max-w-3xl">
        <SheetHeader v-if="selected">
          <SheetTitle>{{ $t('admin.ledger.reconciliation.runTitle') }}</SheetTitle>
          <SheetDescription>
            {{ formatDateTime(selected.createdAt) }} ·
            {{ formatEnum('admin.ledger.enums.runStatus', selected.status) }}
            <span class="font-mono text-xs">· {{ selected.id }}</span>
          </SheetDescription>
        </SheetHeader>
        <div v-if="selected" class="space-y-3 px-4 pb-6">
          <p v-if="selected.error" class="text-sm text-destructive">{{ selected.error }}</p>
          <p v-if="driftsFailure" class="text-sm text-destructive">{{ errorMessage(driftsFailure) }}</p>
          <p v-else-if="driftsLoading" class="text-sm text-muted-foreground">
            {{ $t('admin.ledger.loading') }}
          </p>
          <p v-else-if="drifts.length === 0" class="text-sm text-muted-foreground">
            {{ $t('admin.ledger.reconciliation.noDrift') }}
          </p>
          <Table v-else>
            <TableHeader>
              <TableRow>
                <TableHead>{{ $t('admin.ledger.columns.check') }}</TableHead>
                <TableHead>{{ $t('admin.ledger.columns.asset') }}</TableHead>
                <TableHead>{{ $t('admin.ledger.columns.account') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.ledger.columns.expected') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.ledger.columns.actual') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.ledger.columns.drift') }}</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              <TableRow v-for="(d, i) in drifts" :key="i">
                <TableCell>{{ formatEnum('admin.ledger.enums.check', d.check) }}</TableCell>
                <TableCell class="font-mono text-xs"
                  >{{ d.assetId }} · {{ formatEnum('admin.ledger.enums.book', d.book) }}</TableCell
                >
                <TableCell class="font-mono text-xs">{{ d.accountId ?? '—' }}</TableCell>
                <TableCell class="text-right num">{{ groupDigits(d.expected) }}</TableCell>
                <TableCell class="text-right num">{{ groupDigits(d.actual) }}</TableCell>
                <TableCell class="text-right num text-destructive">{{ groupDigits(d.drift) }}</TableCell>
              </TableRow>
            </TableBody>
          </Table>
        </div>
      </SheetContent>
    </Sheet>
  </div>
</template>
