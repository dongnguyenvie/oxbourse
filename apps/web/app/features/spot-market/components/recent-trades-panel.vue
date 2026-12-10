<script setup lang="ts">
import { computed, toRef } from 'vue';
import { Card } from '~/shared/ui/card';
import { useRecentTrades } from '../composables/use-recent-trades';
import { useSpotMarketStore } from '../spot-market-store';
import type { MarketScale } from '../spot-market-types';

/** XUI-4 / XUI-8: recent trades, newest first; the arrow carries the taker side next to colour. */
const props = defineProps<{ symbol: string; scale: MarketScale }>();

const store = useSpotMarketStore();
const { trades } = useRecentTrades(toRef(props, 'symbol'), toRef(props, 'scale'));
const buyClass = computed(() => (store.colorBlind ? 'text-info' : 'text-success'));
const sellClass = computed(() => (store.colorBlind ? 'text-warning' : 'text-destructive'));
</script>

<template>
  <Card class="flex w-full flex-col gap-2 p-3" :aria-label="$t('spotMarket.trades.title')">
    <h2 class="text-sm font-semibold">{{ $t('spotMarket.trades.title') }}</h2>
    <div class="grid grid-cols-2 text-xs text-muted-foreground">
      <span>{{ $t('spotMarket.book.price') }}</span>
      <span class="text-right">{{ $t('spotMarket.book.size') }}</span>
    </div>
    <!-- XUI-31: one height from the first trade to the fiftieth. -->
    <p v-if="!trades.length" class="h-96 py-6 text-center text-13 text-muted-foreground">
      {{ $t('spotMarket.trades.empty') }}
    </p>
    <ol v-else class="flex h-96 flex-col overflow-y-auto">
      <li
        v-for="trade in trades"
        :key="trade.id"
        class="grid h-5 shrink-0 grid-cols-2 items-center num text-xs"
      >
        <span :class="trade.takerSide === 'buy' ? buyClass : sellClass">
          {{ trade.takerSide === 'buy' ? '▲' : '▼' }} {{ trade.price }}
        </span>
        <span class="text-right">{{ trade.qty }}</span>
      </li>
    </ol>
  </Card>
</template>
