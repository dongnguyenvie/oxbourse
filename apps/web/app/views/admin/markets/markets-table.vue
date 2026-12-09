<script setup lang="ts">
import { Pause, Play } from 'lucide-vue-next';
import { SpotMarketStatus } from '@repo/core';
import type { AdminMarketAsset, AdminMarketRow } from '~/features/admin-markets';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';

const props = defineProps<{
  markets: AdminMarketRow[];
  assets: AdminMarketAsset[];
  loading: boolean;
  pending: string | null;
}>();
const emit = defineEmits<{ halt: [market: AdminMarketRow]; resume: [market: AdminMarketRow] }>();

const codeOf = (id: string) => props.assets.find((asset) => asset.id === id)?.code ?? '—';
</script>

<template>
  <Card class="py-0">
    <SharedSpinner v-if="loading" pane />
    <p v-else-if="!markets.length" class="p-6 text-center text-muted-foreground">
      {{ $t('admin.markets.empty') }}
    </p>
    <Table v-else>
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.markets.columns.symbol') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.markets.columns.tickSize') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.markets.columns.stepSize') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.markets.columns.minNotional') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.markets.columns.fees') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.markets.columns.lastPrice') }}</TableHead>
          <TableHead>{{ $t('admin.markets.columns.status') }}</TableHead>
          <TableHead class="w-32"
            ><span class="sr-only">{{ $t('admin.markets.columns.actions') }}</span></TableHead
          >
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow
          v-for="market in markets"
          :key="market.symbol"
          :class="{ 'opacity-60': pending === market.symbol }"
        >
          <TableCell>
            <div class="font-mono font-medium">{{ market.symbol }}</div>
            <div class="text-xs text-muted-foreground">
              {{ codeOf(market.baseAssetId) }} / {{ codeOf(market.quoteAssetId) }}
            </div>
          </TableCell>
          <TableCell class="text-right font-mono">{{ market.tickSize }}</TableCell>
          <TableCell class="text-right font-mono">{{ market.stepSize }}</TableCell>
          <TableCell class="text-right font-mono">{{ market.minNotional }}</TableCell>
          <TableCell class="text-right font-mono"
            >{{ market.makerFeeBps }} / {{ market.takerFeeBps }}</TableCell
          >
          <TableCell class="text-right font-mono">{{ market.lastPrice ?? '—' }}</TableCell>
          <TableCell>
            <div class="flex flex-wrap gap-1">
              <Badge
                variant="soft"
                :tone="market.status === SpotMarketStatus.TRADING ? 'success' : 'warning'"
                >{{ $t(`admin.markets.status.${market.status}`) }}</Badge
              >
              <Badge v-if="!market.served" variant="secondary">{{ $t('admin.markets.notServed') }}</Badge>
            </div>
          </TableCell>
          <TableCell>
            <Button
              v-if="market.status === SpotMarketStatus.TRADING"
              size="sm"
              variant="outline"
              :disabled="pending === market.symbol"
              @click="emit('halt', market)"
              ><Pause class="size-4" /> {{ $t('admin.markets.halt.button') }}</Button
            >
            <Button
              v-else
              size="sm"
              variant="outline"
              :disabled="pending === market.symbol"
              @click="emit('resume', market)"
              ><Play class="size-4" /> {{ $t('admin.markets.resume.button') }}</Button
            >
          </TableCell>
        </TableRow>
      </TableBody>
    </Table>
  </Card>
</template>
