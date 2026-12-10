<script setup lang="ts">
import { computed } from 'vue';
import { ChevronDown } from 'lucide-vue-next';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from '~/shared/ui/dropdown-menu';
import { splitSymbol } from '../market-display';
import type { TradeMarket } from '../spot-trade-types';
import MarketRow from './market-row.vue';

/**
 * XUI-4: the trade screen's market selector. The trigger is the pair; the menu lists every spot
 * market with its last price and 24h change (`MarketRow`), the current one marked.
 */
const props = defineProps<{ symbol: string; markets: TradeMarket[] }>();
const pair = computed(() => splitSymbol(props.symbol));
</script>

<template>
  <DropdownMenu>
    <DropdownMenuTrigger
      class="flex min-h-11 items-center gap-1.5 rounded-md px-2 text-xl font-bold outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
      :aria-label="$t('spotTrade.market')"
      data-testid="market-picker"
    >
      <span
        >{{ pair.base }}<span class="text-muted-foreground">/{{ pair.quote }}</span></span
      >
      <ChevronDown class="size-4 text-muted-foreground" aria-hidden="true" />
    </DropdownMenuTrigger>
    <DropdownMenuContent align="start" class="w-80 p-1">
      <DropdownMenuLabel
        class="grid grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)_minmax(0,0.8fr)] gap-2 px-3 text-xs font-normal text-muted-foreground"
      >
        <span>{{ $t('spotTrade.overview.pair') }}</span>
        <span class="text-right">{{ $t('spotTrade.overview.last') }}</span>
        <span class="text-right">{{ $t('spotTrade.overview.change') }}</span>
      </DropdownMenuLabel>
      <p v-if="!markets.length" class="px-3 py-6 text-center text-13 text-muted-foreground">
        {{ $t('spotTrade.overview.empty') }}
      </p>
      <DropdownMenuItem v-for="m in markets" :key="m.symbol" as-child class="p-0">
        <MarketRow :market="m" :active="m.symbol === symbol" dense />
      </DropdownMenuItem>
    </DropdownMenuContent>
  </DropdownMenu>
</template>
