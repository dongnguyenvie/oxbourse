<script setup lang="ts">
import { NuxtLink } from '#components';
import { ChevronDown } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from '~/shared/ui/dropdown-menu';
import { DIRECTION_CLASS, formatChangePct } from '~/shared/utils/change-pct';
import type { PerpMarket } from '../futures-trade-types';

/**
 * XUI-15: the futures screen's market selector, like spot's. The trigger is the symbol (from the
 * route, so it is never blank); the menu lists every perp market with its last price, mark price
 * and 24h change, the current one marked.
 */
defineProps<{ symbol: string; markets: PerpMarket[] }>();

const COLUMNS = 'grid grid-cols-[minmax(0,1.4fr)_minmax(0,1fr)_minmax(0,1fr)_minmax(0,0.8fr)] gap-2 px-3';
const changeOf = (m: PerpMarket) => formatChangePct(m.stats24h?.priceChangePct ?? null);
</script>

<template>
  <DropdownMenu>
    <DropdownMenuTrigger
      class="flex min-h-11 items-center gap-1.5 rounded-md px-2 text-xl font-bold outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
      :aria-label="$t('futuresTrade.market')"
      data-testid="perp-market-picker"
    >
      <span>{{ symbol }}</span>
      <ChevronDown class="size-4 text-muted-foreground" aria-hidden="true" />
    </DropdownMenuTrigger>
    <DropdownMenuContent align="start" class="w-[26rem] max-w-[calc(100vw-1rem)] p-1">
      <DropdownMenuLabel :class="COLUMNS" class="text-xs font-normal text-muted-foreground">
        <span>{{ $t('futuresTrade.picker.contract') }}</span>
        <span class="text-right">{{ $t('futuresTrade.lastPrice') }}</span>
        <span class="text-right">{{ $t('futuresTrade.markPrice') }}</span>
        <span class="text-right">{{ $t('common.stats24h.change') }}</span>
      </DropdownMenuLabel>
      <p v-if="!markets.length" class="px-3 py-6 text-center text-13 text-muted-foreground">
        {{ $t('futuresTrade.picker.empty') }}
      </p>
      <DropdownMenuItem v-for="m in markets" :key="m.symbol" as-child class="p-0">
        <NuxtLink
          :to="ROUTES.app.tradeFuturesDetail(m.symbol)"
          :class="[COLUMNS, m.symbol === symbol ? 'bg-accent' : '']"
          class="min-h-9 items-center rounded-md text-13 outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
          :aria-current="m.symbol === symbol ? 'page' : undefined"
          :data-testid="`perp-market-${m.symbol}`"
        >
          <span class="truncate font-semibold">{{ m.symbol }}</span>
          <span class="num text-right font-medium">{{ m.lastPrice ?? '—' }}</span>
          <span class="num text-right text-muted-foreground">{{ m.markPrice ?? '—' }}</span>
          <span
            class="num text-right font-medium"
            :class="changeOf(m) ? DIRECTION_CLASS[changeOf(m)!.direction] : 'text-muted-foreground'"
            >{{ changeOf(m)?.label ?? '—' }}</span
          >
        </NuxtLink>
      </DropdownMenuItem>
    </DropdownMenuContent>
  </DropdownMenu>
</template>
