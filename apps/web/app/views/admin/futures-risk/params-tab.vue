<script setup lang="ts">
import SharedSpinner from '~/shared/components/spinner.vue';
import { useRiskMarkets } from '~/features/admin-futures-risk';
import { useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import { onMounted } from 'vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';

/** Per-symbol risk parameters (FUT-1, RSK-6, RSK-22): max leverage, maintenance margin rate, fees, status. */
const errorMessage = useAdminErrorMessage();
const { formatEnum } = useAdminFormat();
const { markets, loading, failure, refresh } = useRiskMarkets();

const tone = (status: string): 'success' | 'warning' | 'danger' =>
  status === 'TRADING' ? 'success' : status === 'REDUCE_ONLY' ? 'warning' : 'danger';
const percent = (bps: number) => `${bps / 100}%`;

onMounted(refresh);
</script>

<template>
  <div class="space-y-4">
    <div class="flex flex-wrap items-center gap-3">
      <p class="text-sm text-muted-foreground">{{ $t('admin.futuresRisk.params.hint') }}</p>
      <Button variant="outline" class="ml-auto" @click="refresh">{{
        $t('admin.futuresRisk.refresh')
      }}</Button>
    </div>
    <p v-if="failure" class="text-sm text-destructive">{{ errorMessage(failure) }}</p>
    <SharedSpinner v-else-if="loading && markets.length === 0" pane />
    <p v-else-if="!loading && markets.length === 0" class="text-sm text-muted-foreground">
      {{ $t('admin.futuresRisk.params.empty') }}
    </p>
    <Table v-else>
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.futuresRisk.columns.symbol') }}</TableHead>
          <TableHead>{{ $t('admin.futuresRisk.columns.status') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.maxLeverage') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.mmr') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.fees') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.mark') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.last') }}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow v-for="m in markets" :key="m.symbol">
          <TableCell>{{ m.symbol }}</TableCell>
          <TableCell>
            <Badge variant="soft" :tone="tone(m.status)">{{
              formatEnum('admin.futuresRisk.enums.marketStatus', m.status)
            }}</Badge>
          </TableCell>
          <TableCell class="text-right num">{{ m.maxLeverage }}×</TableCell>
          <TableCell class="text-right num">{{ percent(m.mmrBps) }}</TableCell>
          <TableCell class="text-right num"
            >{{ percent(m.makerFeeBps) }} / {{ percent(m.takerFeeBps) }}</TableCell
          >
          <TableCell class="text-right num">{{ m.markPrice ?? '—' }}</TableCell>
          <TableCell class="text-right num">{{ m.lastPrice ?? '—' }}</TableCell>
        </TableRow>
      </TableBody>
    </Table>
  </div>
</template>
