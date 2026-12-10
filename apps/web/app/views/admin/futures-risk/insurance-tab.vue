<script setup lang="ts">
import SharedSpinner from '~/shared/components/spinner.vue';
import { groupDigits, useRiskInsuranceFund } from '~/features/admin-futures-risk';
import { useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import { onMounted } from 'vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';

/** The insurance fund (RSK-21, RSK-22): balance, the symbols paused to reduce-only, and every entry that moved it. */
const errorMessage = useAdminErrorMessage();
const { formatDateTime, formatEnum } = useAdminFormat();
const insurance = useRiskInsuranceFund();
const { fund, fundFailure, flows } = insurance;
const { rows, loading, busy, failure, pages } = flows;

onMounted(insurance.refresh);
</script>

<template>
  <div class="space-y-4">
    <div class="flex flex-wrap items-start gap-4">
      <div v-if="fund" class="space-y-1">
        <p class="text-sm text-muted-foreground">
          {{ $t('admin.futuresRisk.insurance.balance', { asset: fund.assetCode }) }}
        </p>
        <p
          class="font-mono text-3xl font-extrabold tabular-nums"
          :class="fund.balance.startsWith('-') ? 'text-destructive' : undefined"
        >
          {{ groupDigits(fund.balance) }}
        </p>
        <p class="text-xs text-muted-foreground">
          {{ $t('admin.futuresRisk.insurance.scale', { scale: fund.scale }) }}
        </p>
        <div class="flex flex-wrap items-center gap-2 pt-1">
          <span class="text-sm">{{ $t('admin.futuresRisk.insurance.paused') }}</span>
          <Badge v-for="s in fund.reduceOnlySymbols ?? []" :key="s" variant="soft" tone="danger">{{
            s
          }}</Badge>
          <span v-if="!(fund.reduceOnlySymbols ?? []).length" class="text-sm text-muted-foreground">{{
            $t('admin.futuresRisk.insurance.none')
          }}</span>
        </div>
      </div>
      <Button variant="outline" class="ml-auto" :disabled="busy" @click="insurance.refresh">{{
        $t('admin.futuresRisk.refresh')
      }}</Button>
    </div>
    <p v-if="fundFailure" class="text-sm text-destructive">{{ errorMessage(fundFailure) }}</p>
    <h2 class="text-lg font-bold">{{ $t('admin.futuresRisk.insurance.flows') }}</h2>
    <p v-if="failure" class="text-sm text-destructive">{{ errorMessage(failure) }}</p>
    <SharedSpinner v-else-if="loading && rows.length === 0" pane />
    <p v-else-if="!loading && rows.length === 0" class="text-sm text-muted-foreground">
      {{ $t('admin.futuresRisk.insurance.empty') }}
    </p>
    <Table v-else :class="busy ? 'opacity-60' : undefined">
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.futuresRisk.columns.date') }}</TableHead>
          <TableHead>{{ $t('admin.futuresRisk.columns.kind') }}</TableHead>
          <TableHead>{{ $t('admin.futuresRisk.columns.reference') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.fundDelta') }}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow v-for="r in rows" :key="r.entryId">
          <TableCell class="whitespace-nowrap">{{ formatDateTime(r.createdAt) }}</TableCell>
          <TableCell>{{ formatEnum('admin.futuresRisk.enums.kind', r.kind) }}</TableCell>
          <TableCell class="font-mono text-xs">{{ r.reference ?? r.entryId }}</TableCell>
          <TableCell class="text-right num">{{ groupDigits(r.fundDelta) }}</TableCell>
        </TableRow>
      </TableBody>
    </Table>
    <SharedPaginationControls
      :page="pages.page.value"
      :page-count="pages.pageCount.value"
      :disabled="busy"
      :next-disabled="!pages.hasNext.value || busy"
      @update:page="flows.goTo"
    />
  </div>
</template>
