<script setup lang="ts">
import { computed, toRef, watch } from 'vue';
import { NuxtLink } from '#components';
import { useTicker } from '~/features/spot-market';
import { ROUTES } from '~/core/navigation/routes';
import { DIRECTION_CLASS, formatChangePct, splitSymbol } from '../market-display';
import type { TradeMarket } from '../spot-trade-types';

/**
 * One market in a list (the Home overview, the trade screen's market picker): pair, last price
 * and 24h change in the up / down colour, from the live ticker once it speaks (XUI-8) and the
 * REST `lastPrice` until then. It reports its change so the list can sort gainers and losers.
 */
const props = withDefaults(
  defineProps<{ market: TradeMarket; active?: boolean; dense?: boolean; variant?: 'row' | 'tape' }>(),
  { active: false, dense: false, variant: 'row' },
);
const emit = defineEmits<{ change: [symbol: string, pct: number | null] }>();

const scale = computed(() => ({ tickSize: props.market.tickSize, lotSize: props.market.stepSize }));
const ticker = useTicker(toRef(props.market, 'symbol'), scale);
const pair = computed(() => splitSymbol(props.market.symbol));
const last = computed(() => ticker.last.value ?? props.market.lastPrice ?? null);
const change = computed(() => formatChangePct(ticker.change24hPct.value));

watch(
  () => ticker.change24hPct.value,
  (pct) => emit('change', props.market.symbol, pct === null ? null : Number(pct)),
  { immediate: true },
);
</script>

<template>
  <NuxtLink
    v-if="variant === 'tape'"
    :to="ROUTES.app.tradeSpotDetail(market.symbol)"
    class="flex shrink-0 items-baseline gap-2 rounded-sm text-13 outline-none focus-visible:ring-2 focus-visible:ring-ring"
  >
    <span class="font-semibold">{{ pair.base }}/{{ pair.quote }}</span>
    <span class="num">{{ last ?? '—' }}</span>
    <span class="num" :class="change ? DIRECTION_CLASS[change.direction] : 'text-muted-foreground'">{{
      change?.label ?? '—'
    }}</span>
  </NuxtLink>
  <NuxtLink
    v-else
    :to="ROUTES.app.tradeSpotDetail(market.symbol)"
    class="grid grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)_minmax(0,0.8fr)] items-center gap-2 rounded-md px-3 transition-colors outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
    :class="[dense ? 'min-h-9 text-13' : 'min-h-12 text-sm', active ? 'bg-accent' : '']"
    :aria-current="active ? 'page' : undefined"
    :data-testid="`market-${market.symbol}`"
  >
    <span class="flex min-w-0 items-center gap-2.5">
      <span
        v-if="!dense"
        class="flex size-7 shrink-0 items-center justify-center rounded-full bg-secondary text-2xs font-bold"
        aria-hidden="true"
        >{{ pair.base.slice(0, 1) }}</span
      >
      <span class="truncate"
        ><span class="font-semibold">{{ pair.base }}</span
        ><span class="text-muted-foreground">/{{ pair.quote }}</span></span
      >
    </span>
    <span class="num text-right font-medium">{{ last ?? '—' }}</span>
    <span
      class="num text-right font-medium"
      :class="change ? DIRECTION_CLASS[change.direction] : 'text-muted-foreground'"
      >{{ change?.label ?? '—' }}</span
    >
  </NuxtLink>
</template>
