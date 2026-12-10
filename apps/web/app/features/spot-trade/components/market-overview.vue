<script setup lang="ts">
import { computed, reactive, ref } from 'vue';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import SharedEmptyState from '~/shared/components/empty-state.vue';
import SharedLoadError from '~/shared/components/load-error.vue';
import { Skeleton } from '~/shared/ui/skeleton';
import type { SpotMarketsState } from '../composables/use-spot-markets';
import MarketRow from './market-row.vue';

/**
 * The market overview of the Home pages (web-shell *Home*): tabs Hot / Gainers / Losers / New
 * over the spot markets, each row with pair, last price and 24h change. Hot is the listing order,
 * New the newest listing first, Gainers and Losers sort by the live 24h change. The caller owns
 * the markets list (`useSpotMarkets`) and loads it, so a page shares one list with its tape.
 */
const props = withDefaults(defineProps<{ markets: SpotMarketsState; limit?: number }>(), { limit: 8 });

const TABS = ['hot', 'gainers', 'losers', 'new'] as const;
type Tab = (typeof TABS)[number];

const errorMessage = useErrorMessage('spotTrade');
const tab = ref<Tab>('hot');
const changes = reactive(new Map<string, number | null>());

const rows = computed(() => {
  const list = [...props.markets.markets.value];
  const pct = (symbol: string) => changes.get(symbol) ?? null;
  if (tab.value === 'new') list.reverse();
  if (tab.value === 'gainers' || tab.value === 'losers') {
    const sign = tab.value === 'gainers' ? -1 : 1;
    list.sort((a, b) => {
      const x = pct(a.symbol);
      const y = pct(b.symbol);
      if (x === null) return y === null ? 0 : 1;
      if (y === null) return -1;
      return sign * (x - y);
    });
  }
  return list.slice(0, props.limit);
});

function onChange(symbol: string, pct: number | null) {
  changes.set(symbol, pct);
}
</script>

<template>
  <section
    class="flex flex-col rounded-lg border border-border bg-card"
    :aria-label="$t('spotTrade.overview.title')"
  >
    <div class="flex items-center gap-5 border-b border-border px-4" role="tablist">
      <button
        v-for="item in TABS"
        :key="item"
        type="button"
        role="tab"
        class="-mb-px min-h-11 border-b-2 px-0.5 text-sm font-semibold transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring"
        :class="
          tab === item
            ? 'border-primary text-foreground'
            : 'border-transparent text-muted-foreground hover:text-foreground'
        "
        :aria-selected="tab === item"
        @click="tab = item"
      >
        {{ $t(`spotTrade.overview.tabs.${item}`) }}
      </button>
    </div>
    <div
      class="grid grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)_minmax(0,0.8fr)] gap-2 px-7 pt-3 pb-1 text-xs text-muted-foreground"
    >
      <span>{{ $t('spotTrade.overview.pair') }}</span>
      <span class="text-right">{{ $t('spotTrade.overview.last') }}</span>
      <span class="text-right">{{ $t('spotTrade.overview.change') }}</span>
    </div>
    <div class="flex flex-col px-1 pb-2">
      <SharedLoadError
        v-if="markets.failure.value && !markets.loaded.value"
        :message="errorMessage(markets.failure.value)"
        @retry="markets.refresh"
      />
      <template v-else-if="!markets.loaded.value">
        <div v-for="n in limit" :key="n" class="flex min-h-12 items-center gap-3 px-3" aria-hidden="true">
          <Skeleton class="size-7 rounded-full" />
          <Skeleton class="h-4 flex-1" />
          <Skeleton class="h-4 w-16" />
        </div>
      </template>
      <SharedEmptyState
        v-else-if="!rows.length"
        :title="$t('spotTrade.overview.empty')"
        :description="$t('spotTrade.overview.emptyHint')"
      />
      <MarketRow v-for="m in rows" v-else :key="m.symbol" :market="m" @change="onChange" />
    </div>
  </section>
</template>
