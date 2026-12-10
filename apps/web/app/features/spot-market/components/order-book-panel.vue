<script setup lang="ts">
import { computed, ref, toRef } from 'vue';
import { Card } from '~/shared/ui/card';
import { Skeleton } from '~/shared/ui/skeleton';
import { Switch } from '~/shared/ui/switch';
import { useDepthBook } from '../composables/use-depth-book';
import { useSpotMarketStore } from '../spot-market-store';
import type { DepthSnapshot, MarketScale } from '../spot-market-types';
import OrderBookRow from './order-book-row.vue';

/**
 * XUI-4 / XUI-8 / XUI-31: order book with grouping, depth bars and the colour-blind toggle. The
 * column is 288px on desktop (mockup README); rows are 20px, numbers tabular, and each side always
 * has the same number of rows, so the panel keeps one height in every state. Up/down never rely on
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
const { ladder, spread, ready, failed, resync } = useDepthBook({
  symbol: toRef(props, 'symbol'),
  scale: toRef(props, 'scale'),
  groupTicks,
  loadSnapshot: props.loadSnapshot,
});
const empty = computed(() => [...ladder.value.asks, ...ladder.value.bids].every((slot) => !slot.row));
const askClass = computed(() => (store.colorBlind ? 'text-warning' : 'text-destructive'));
const bidClass = computed(() => (store.colorBlind ? 'text-info' : 'text-success'));
const askBar = computed(() => (store.colorBlind ? 'bg-warning/15' : 'bg-destructive/15'));
const bidBar = computed(() => (store.colorBlind ? 'bg-info/15' : 'bg-success/15'));
const sides = computed(() => [
  { id: 'asks', slots: ladder.value.asks, arrow: '▼', price: askClass.value, bar: askBar.value },
  { id: 'bids', slots: ladder.value.bids, arrow: '▲', price: bidClass.value, bar: bidBar.value },
]);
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
    <div class="relative">
      <template v-for="side in sides" :key="side.id">
        <div
          v-if="side.id === 'bids'"
          class="border-y border-border py-1 text-center num text-xs text-muted-foreground"
        >
          <template v-if="spread !== null">{{ $t('spotMarket.book.spread') }} {{ spread }}</template>
          <template v-else>—</template>
        </div>
        <ol class="flex flex-col" :aria-label="$t(`spotMarket.book.${side.id}`)">
          <template v-for="slot in side.slots" :key="slot.key">
            <OrderBookRow
              v-if="slot.row"
              v-bind="slot.row"
              :arrow="side.arrow"
              :price-class="side.price"
              :bar-class="side.bar"
            />
            <li v-else class="h-5" aria-hidden="true" />
          </template>
        </ol>
      </template>
      <!-- The states lie over the ladder, so none of them changes the panel's height. -->
      <div
        v-if="!ready && !failed"
        class="absolute inset-0 flex flex-col justify-between bg-card"
        role="status"
        :aria-label="$t('spotMarket.book.loading')"
      >
        <Skeleton v-for="n in 20" :key="n" class="h-4" />
      </div>
      <p
        v-else-if="failed"
        class="absolute inset-x-0 top-0 bg-card py-1 text-center text-xs text-destructive"
        role="alert"
      >
        {{ $t('spotMarket.book.failed') }}
        <button type="button" class="underline" @click="resync()">{{ $t('spotMarket.retry') }}</button>
      </p>
      <p
        v-else-if="empty"
        class="absolute inset-0 flex items-center justify-center bg-card text-13 text-muted-foreground"
      >
        {{ $t('spotMarket.book.empty') }}
      </p>
    </div>
  </Card>
</template>
