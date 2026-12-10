<script setup lang="ts">
import SharedSpinner from '~/shared/components/spinner.vue';
import { groupDigits, useRiskLiquidations } from '~/features/admin-futures-risk';
import { useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import { onMounted } from 'vue';
import { Button } from '~/shared/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';

/** Liquidation entries of the ledger (RSK-25): what each moved and what it did to the fund. */
const errorMessage = useAdminErrorMessage();
const { formatDateTime } = useAdminFormat();
const list = useRiskLiquidations();
const { rows, loading, busy, failure, pages } = list;

onMounted(list.refresh);
</script>

<template>
  <div class="space-y-4">
    <div class="flex flex-wrap items-center gap-3">
      <p class="text-sm text-muted-foreground">{{ $t('admin.futuresRisk.liquidations.hint') }}</p>
      <Button variant="outline" class="ml-auto" :disabled="busy" @click="list.refresh">{{
        $t('admin.futuresRisk.refresh')
      }}</Button>
    </div>
    <p v-if="failure" class="text-sm text-destructive">{{ errorMessage(failure) }}</p>
    <SharedSpinner v-else-if="loading && rows.length === 0" pane />
    <p v-else-if="!loading && rows.length === 0" class="text-sm text-muted-foreground">
      {{ $t('admin.futuresRisk.liquidations.empty') }}
    </p>
    <Table v-else :class="busy ? 'opacity-60' : undefined">
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.futuresRisk.columns.date') }}</TableHead>
          <TableHead>{{ $t('admin.futuresRisk.columns.reference') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.volume') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.fundDelta') }}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow v-for="r in rows" :key="r.entryId">
          <TableCell class="whitespace-nowrap">{{ formatDateTime(r.createdAt) }}</TableCell>
          <TableCell class="font-mono text-xs">{{ r.reference ?? r.entryId }}</TableCell>
          <TableCell class="text-right num">{{ groupDigits(r.volume) }}</TableCell>
          <TableCell class="text-right num">{{ groupDigits(r.fundDelta) }}</TableCell>
        </TableRow>
      </TableBody>
    </Table>
    <SharedPaginationControls
      :page="pages.page.value"
      :page-count="pages.pageCount.value"
      :disabled="busy"
      :next-disabled="!pages.hasNext.value || busy"
      @update:page="list.goTo"
    />
  </div>
</template>
