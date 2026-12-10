<script setup lang="ts">
import type { SpotMarketsState } from '../composables/use-spot-markets';
import MarketRow from './market-row.vue';

/** The ticker strip under the Home hero: every spot market with last price and 24h change. */
defineProps<{ markets: SpotMarketsState }>();
</script>

<template>
  <div
    v-if="markets.markets.value.length"
    class="border-y border-border bg-popover"
    role="region"
    :aria-label="$t('spotTrade.overview.tape')"
  >
    <div class="mx-auto flex max-w-7xl gap-8 overflow-x-auto px-4 py-3 [scrollbar-width:none] sm:px-6">
      <MarketRow v-for="m in markets.markets.value" :key="m.symbol" :market="m" variant="tape" />
    </div>
  </div>
</template>
