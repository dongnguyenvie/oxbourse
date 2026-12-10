<script setup lang="ts">
import { ratioTone, useRiskMarkets, useRiskPositions } from '~/features/admin-futures-risk';
import { useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import { computed, onMounted } from 'vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';

/** Open positions by margin ratio (RSK-3): the ones nearest to liquidation first. */
const errorMessage = useAdminErrorMessage();
const { formatEnum } = useAdminFormat();
const positions = useRiskPositions();
const { rows, loading, busy, failure, pages, symbol } = positions;
const { markets, refresh: loadMarkets } = useRiskMarkets();

const ALL = 'all';
const symbolFilter = computed({
  get: () => symbol.value || ALL,
  set: (value: string) => {
    symbol.value = value === ALL ? '' : value;
    void positions.refresh();
  },
});

onMounted(() => {
  void loadMarkets();
  void positions.refresh();
});
</script>

<template>
  <div class="space-y-4">
    <div class="flex flex-wrap items-end gap-3">
      <div class="grid gap-1">
        <Label class="text-xs text-muted-foreground">{{ $t('admin.futuresRisk.columns.symbol') }}</Label>
        <Select v-model="symbolFilter">
          <SelectTrigger class="w-48" :aria-label="$t('admin.futuresRisk.columns.symbol')"
            ><SelectValue
          /></SelectTrigger>
          <SelectContent>
            <SelectItem :value="ALL">{{ $t('admin.futuresRisk.allSymbols') }}</SelectItem>
            <SelectItem v-for="m in markets" :key="m.symbol" :value="m.symbol">{{ m.symbol }}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <p class="text-sm text-muted-foreground">{{ $t('admin.futuresRisk.positions.hint') }}</p>
      <Button variant="outline" class="ml-auto" :disabled="busy" @click="positions.refresh">{{
        $t('admin.futuresRisk.refresh')
      }}</Button>
    </div>
    <p v-if="failure" class="text-sm text-destructive">{{ errorMessage(failure) }}</p>
    <p v-else-if="!loading && rows.length === 0" class="text-sm text-muted-foreground">
      {{ $t('admin.futuresRisk.positions.empty') }}
    </p>
    <Table v-else :class="busy ? 'opacity-60' : undefined">
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.futuresRisk.columns.member') }}</TableHead>
          <TableHead>{{ $t('admin.futuresRisk.columns.symbol') }}</TableHead>
          <TableHead>{{ $t('admin.futuresRisk.columns.direction') }}</TableHead>
          <TableHead>{{ $t('admin.futuresRisk.columns.marginType') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.quantity') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.entry') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.mark') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.liquidation') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.margin') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.leverage') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.futuresRisk.columns.ratio') }}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        <!-- hedge mode: a long and a short row per member and symbol (RSK-53) -->
        <TableRow v-for="r in rows" :key="`${r.memberId}:${r.position.symbol}:${r.position.positionSide}`">
          <TableCell class="font-mono text-xs">{{ r.memberId }}</TableCell>
          <TableCell>{{ r.position.symbol }}</TableCell>
          <!-- the label keys are upper case, whatever case the value comes in -->
          <TableCell>{{
            formatEnum('admin.futuresRisk.enums.direction', r.position.direction.toUpperCase())
          }}</TableCell>
          <TableCell>{{ formatEnum('admin.futuresRisk.enums.marginType', r.position.marginType) }}</TableCell>
          <TableCell class="text-right font-mono tabular-nums">{{ r.position.quantity }}</TableCell>
          <TableCell class="text-right font-mono tabular-nums">{{ r.position.entryPrice ?? '—' }}</TableCell>
          <TableCell class="text-right font-mono tabular-nums">{{ r.position.markPrice ?? '—' }}</TableCell>
          <TableCell class="text-right font-mono tabular-nums">{{
            r.position.liquidationPrice ?? '—'
          }}</TableCell>
          <TableCell class="text-right font-mono tabular-nums">{{ r.position.margin }}</TableCell>
          <TableCell class="text-right font-mono tabular-nums">{{ r.position.leverage }}×</TableCell>
          <TableCell class="text-right">
            <Badge variant="soft" :tone="ratioTone(r.position.marginRatio)">{{
              r.position.marginRatio ?? '—'
            }}</Badge>
          </TableCell>
        </TableRow>
      </TableBody>
    </Table>
    <SharedPaginationControls
      :page="pages.page.value"
      :page-count="pages.pageCount.value"
      :disabled="busy"
      :next-disabled="!pages.hasNext.value || busy"
      @update:page="positions.goTo"
    />
  </div>
</template>
