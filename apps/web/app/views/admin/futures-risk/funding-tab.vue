<script setup lang="ts">
import SharedSpinner from '~/shared/components/spinner.vue';
import { useRiskFunding, useRiskMarkets } from '~/features/admin-futures-risk';
import { useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import { computed, onMounted } from 'vue';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';

/** Funding history of one symbol (RSK-30, RSK-32): the rate, the mark at the funding time, skipped times. */
const errorMessage = useAdminErrorMessage();
const { formatDateTime, formatEnum } = useAdminFormat();
const funding = useRiskFunding();
const { rows, symbol, nextFundingTime, loading, failure } = funding;
const { markets, refresh: loadMarkets } = useRiskMarkets();

const selected = computed({
  get: () => symbol.value || undefined,
  set: (value: string | undefined) => {
    symbol.value = value ?? '';
    void funding.load();
  },
});
const at = (ms: number) => formatDateTime(new Date(ms).toISOString());

onMounted(async () => {
  await loadMarkets();
  if (!symbol.value && markets.value[0]) selected.value = markets.value[0].symbol;
});
</script>

<template>
  <div class="space-y-4">
    <div class="flex flex-wrap items-end gap-3">
      <div class="grid gap-1">
        <Label class="text-xs text-muted-foreground">{{ $t('admin.futuresRisk.columns.symbol') }}</Label>
        <Select v-model="selected">
          <SelectTrigger class="w-48" :aria-label="$t('admin.futuresRisk.columns.symbol')"
            ><SelectValue
          /></SelectTrigger>
          <SelectContent>
            <SelectItem v-for="m in markets" :key="m.symbol" :value="m.symbol">{{ m.symbol }}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <p v-if="nextFundingTime" class="text-sm text-muted-foreground">
        {{ $t('admin.futuresRisk.funding.next', { time: at(nextFundingTime) }) }}
      </p>
    </div>
    <p v-if="failure" class="text-sm text-destructive">{{ errorMessage(failure) }}</p>
    <SharedSpinner v-else-if="loading && symbol && rows.length === 0" pane />
    <p v-else-if="!loading && symbol && rows.length === 0" class="text-sm text-muted-foreground">
      {{ $t('admin.futuresRisk.funding.empty') }}
    </p>
    <Table v-else-if="rows.length > 0" :class="loading ? 'opacity-60' : undefined">
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.futuresRisk.columns.fundingTime') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.rate') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.markTicks') }}</TableHead>
          <TableHead>{{ $t('admin.futuresRisk.columns.skipped') }}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow v-for="r in rows" :key="r.fundingTime">
          <TableCell class="whitespace-nowrap">{{ at(r.fundingTime) }}</TableCell>
          <TableCell class="text-right num">{{ r.rate ?? '—' }}</TableCell>
          <TableCell class="text-right num">{{ r.markTicks ?? '—' }}</TableCell>
          <TableCell>{{
            r.skipped ? formatEnum('admin.futuresRisk.enums.skipped', r.skipped) : '—'
          }}</TableCell>
        </TableRow>
      </TableBody>
    </Table>
  </div>
</template>
