<script setup lang="ts">
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import type { PerpMarket } from '../futures-trade-types';

/**
 * XUI-22: the market's risk-limit tiers (RSK-50) from `listFuturesMarkets` `brackets`: the notional
 * range of each bracket in the settle asset, its max leverage and its maintenance margin rate. The
 * rate is basis points shown as a percentage; every amount is the API's decimal string (XUI-7).
 */
defineProps<{ market: PerpMarket; settleCode: string }>();

const percent = (bps: number) => `${bps / 100}%`;
</script>

<template>
  <details class="rounded-lg border border-border bg-card px-3 py-2 text-xs">
    <summary class="cursor-pointer font-semibold">{{ $t('futuresTrade.brackets.title') }}</summary>
    <p class="mt-1 text-muted-foreground">{{ $t('futuresTrade.brackets.hint') }}</p>
    <Table class="mt-2">
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('futuresTrade.brackets.col.bracket') }}</TableHead>
          <TableHead class="text-right">{{
            $t('futuresTrade.brackets.col.notional', { asset: settleCode })
          }}</TableHead>
          <TableHead class="text-right">{{ $t('futuresTrade.brackets.col.maxLeverage') }}</TableHead>
          <TableHead class="text-right">{{ $t('futuresTrade.brackets.col.mmr') }}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow v-for="b in market.brackets" :key="b.bracket">
          <TableCell>{{ b.bracket }}</TableCell>
          <TableCell class="text-right font-mono tabular-nums">
            {{
              b.notionalCap === null || b.notionalCap === undefined
                ? $t('futuresTrade.brackets.above', { floor: b.notionalFloor })
                : $t('futuresTrade.brackets.range', { floor: b.notionalFloor, cap: b.notionalCap })
            }}
          </TableCell>
          <TableCell class="text-right font-mono tabular-nums">{{ b.maxLeverage }}×</TableCell>
          <TableCell class="text-right font-mono tabular-nums">{{ percent(b.mmrBps) }}</TableCell>
        </TableRow>
      </TableBody>
    </Table>
  </details>
</template>
