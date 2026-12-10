<script setup lang="ts">
import { computed, toRef } from 'vue';
import { Card } from '~/shared/ui/card';
import { Skeleton } from '~/shared/ui/skeleton';
import { Switch } from '~/shared/ui/switch';
import { useDepthBook } from '../composables/use-depth-book';
import { useSpotMarketStore } from '../spot-market-store';
import type { DepthSnapshot, MarketScale } from '../spot-market-types';
import { ref } from 'vue';
import { fromDisplay, toDisplay } from '@repo/core';
import { decimalsOf } from '../decimal';

/**
 * XUI-4 / XUI-8: order book with grouping, depth bars and the colour-blind toggle. The column is
 * 288px on desktop (mockup README); rows are 20px, numbers tabular mono. Up/down never rely on
 * colour alone: bids and asks sit in separate halves and the spread row carries the labels.
 */
const props = defineProps<{
  symbol: string;
  scale: MarketScale;
  loadSnapshot: (symbol: string) => Promise<DepthSnapshot>;
}>();

const GROUPS = [1, 10, 100, 1000];
const store = useSpotMarketStore();
const groupTicks = ref(1);
const { bids, asks, ready, failed, resync } = useDepthBook({
  symbol: toRef(props, 'symbol'),
  scale: toRef(props, 'scale'),
  groupTicks,
  loadSnapshot: props.loadSnapshot,
});
/** Asks render top-down from the farthest to the best so the spread sits in the middle. */
const askRows = computed(() => [...asks.value].reverse());
const askClass = computed(() => (store.colorBlind ? 'text-warning' : 'text-destructive'));
const bidClass = computed(() => (store.colorBlind ? 'text-info' : 'text-success'));
/** Best ask minus best bid at the tick's decimals (exact, no float), `null` while a side is empty (XUI-4). */
const spread = computed(() => {
  const ask = asks.value[0];
  const bid = bids.value[0];
  if (!ask || !bid) return null;
  const d = decimalsOf(props.scale.tickSize);
  return toDisplay(fromDisplay(ask.price, d) - fromDisplay(bid.price, d), d);
});
const askBar = computed(() => (store.colorBlind ? 'bg-warning/15' : 'bg-destructive/15'));
const bidBar = computed(() => (store.colorBlind ? 'bg-info/15' : 'bg-success/15'));
</script>

<template>
  <Card class="flex w-full flex-col gap-2 p-3" :aria-label="$t('spotMarket.book.title')">
    <header class="flex items-center justify-between gap-2">
      <h2 class="text-sm font-semibold">{{ $t('spotMarket.book.title') }}</h2>
      <label class="flex items-center gap-2 text-xs text-muted-foreground">
        {{ $t('spotMarket.colorBlind') }}
        <Switch :model-value="store.colorBlind" @update:model-value="store.setColorBlind($event)" />
      </label>
    </header>
    <div class="flex items-center gap-1 text-xs">
      <span class="text-muted-foreground">{{ $t('spotMarket.book.group') }}</span>
      <button
        v-for="step in GROUPS"
        :key="step"
        type="button"
        class="num rounded-sm px-2 py-0.5 outline-none focus-visible:ring-2 focus-visible:ring-ring"
        :aria-pressed="groupTicks === step"
        :class="groupTicks === step ? 'bg-primary text-primary-foreground' : 'text-muted-foreground'"
        @click="groupTicks = step"
      >
        {{ step }}
      </button>
    </div>
    <div class="grid grid-cols-3 text-xs text-muted-foreground">
      <span>{{ $t('spotMarket.book.price') }}</span>
      <span class="text-right">{{ $t('spotMarket.book.size') }}</span>
      <span class="text-right">{{ $t('spotMarket.book.total') }}</span>
    </div>
    <p v-if="failed" class="text-xs text-destructive">
      {{ $t('spotMarket.book.failed') }}
      <button type="button" class="underline" @click="resync()">{{ $t('spotMarket.retry') }}</button>
    </p>
    <div
      v-else-if="!ready"
      class="flex flex-col gap-1"
      role="status"
      :aria-label="$t('spotMarket.book.loading')"
    >
      <Skeleton v-for="n in 12" :key="n" class="h-4" />
    </div>
    <p v-else-if="!askRows.length && !bids.length" class="py-8 text-center text-13 text-muted-foreground">
      {{ $t('spotMarket.book.empty') }}
    </p>
    <template v-else>
      <ol class="flex flex-col" :aria-label="$t('spotMarket.book.asks')">
        <li
          v-for="row in askRows"
          :key="row.price"
          class="relative grid h-5 grid-cols-3 items-center num text-xs"
        >
          <span
            class="absolute inset-y-0 right-0"
            :class="askBar"
            :style="{ width: `${row.depth * 100}%` }"
          />
          <span class="relative" :class="askClass">▼ {{ row.price }}</span>
          <span class="relative text-right">{{ row.qty }}</span>
          <span class="relative text-right text-muted-foreground">{{ row.total }}</span>
        </li>
      </ol>
      <div class="border-y border-border py-1 text-center num text-xs text-muted-foreground">
        <template v-if="spread !== null">{{ $t('spotMarket.book.spread') }} {{ spread }}</template>
        <template v-else>—</template>
      </div>
      <ol class="flex flex-col" :aria-label="$t('spotMarket.book.bids')">
        <li
          v-for="row in bids"
          :key="row.price"
          class="relative grid h-5 grid-cols-3 items-center num text-xs"
        >
          <span
            class="absolute inset-y-0 right-0"
            :class="bidBar"
            :style="{ width: `${row.depth * 100}%` }"
          />
          <span class="relative" :class="bidClass">▲ {{ row.price }}</span>
          <span class="relative text-right">{{ row.qty }}</span>
          <span class="relative text-right text-muted-foreground">{{ row.total }}</span>
        </li>
      </ol>
    </template>
  </Card>
</template>
