<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { navigateTo, useHead, useI18n } from '#imports';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { ROUTES } from '~/core/navigation/routes';
import { CandleChart } from '~/features/chart';
import { FuturesPositionsTable, useFuturesPositions } from '~/features/futures-positions';
import {
  FuturesModeControls,
  FuturesOrderForm,
  MarketBrackets,
  fetchPerpDepth,
  useFuturesModes,
  usePerpMarkets,
  type PerpSide,
  type SettleFunds,
} from '~/features/futures-trade';
import { OrderBookPanel } from '~/features/spot-market';
import { useWallet } from '~/features/wallet';
import EmptyState from '~/shared/components/empty-state.vue';
import LoadError from '~/shared/components/load-error.vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Skeleton } from '~/shared/ui/skeleton';

/**
 * XUI-5 / XUI-15: the futures screen at `/app/trade/futures/:symbol`. Spot's grid
 * `[chart 1fr | book 288 | form 304]` with the positions tab under the chart; the book is the spot
 * panel fed by `getFuturesDepth` and `depth.<symbol>` (FUT-20); under 760px one column with a
 * sticky long / short bar that jumps to the form. XUI-22: the margin type and position mode
 * controls above the form, the market's risk-limit tiers under it.
 */
const props = defineProps<{ symbol: string }>();

const { t } = useI18n();
const marketsError = useErrorMessage('futuresTrade');
const markets = usePerpMarkets();
const wallet = useWallet();
const positions = useFuturesPositions();
const modes = useFuturesModes(computed(() => props.symbol));
const side = ref<PerpSide>('BUY');

const market = computed(() => markets.market(props.symbol));
const scale = computed(() => ({
  tickSize: market.value?.tickSize ?? '1',
  lotSize: market.value?.stepSize ?? '1',
}));
const funds = computed<SettleFunds | null>(() => {
  const asset = wallet.assets.value.find((a) => a.id === market.value?.settleAssetId);
  if (!asset) return null;
  return { code: asset.code, scale: asset.scale, availableMinor: wallet.availableMinor(asset.id, 'futures') };
});
const positionLeverage = computed(
  () => positions.positions.value.find((p) => p.symbol === props.symbol)?.leverage ?? null,
);

useHead({ title: () => t('futuresTrade.title', { symbol: props.symbol }) });
onMounted(() => {
  void markets.refresh();
  void wallet.refresh();
  void modes.refresh();
});

function onModesChanged() {
  void positions.refresh();
}
function onPlaced() {
  void positions.refresh();
  void markets.refresh();
  void wallet.refresh();
}
function pickMarket(value: unknown) {
  if (typeof value === 'string' && value !== props.symbol) {
    void navigateTo(ROUTES.app.tradeFuturesDetail(value));
  }
}
function jumpToForm(next: PerpSide) {
  side.value = next;
  document.getElementById('futures-order-form')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
}
</script>

<template>
  <section class="trade-grid px-2 py-2 md:px-4">
    <header
      class="area-tk flex flex-wrap items-center gap-3 rounded-lg border border-border bg-card px-3 py-2"
    >
      <Select :model-value="symbol" @update:model-value="pickMarket">
        <SelectTrigger class="h-8 w-48 font-mono font-semibold" :aria-label="$t('futuresTrade.market')">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem v-for="s in markets.symbols.value" :key="s" :value="s">{{ s }}</SelectItem>
          <SelectItem v-if="!markets.symbols.value.includes(symbol)" :value="symbol">{{ symbol }}</SelectItem>
        </SelectContent>
      </Select>
      <template v-if="market">
        <span class="font-mono text-lg font-semibold tabular-nums">{{ market.lastPrice ?? '—' }}</span>
        <span class="text-xs text-muted-foreground">{{ $t('futuresTrade.lastPrice') }}</span>
        <span class="font-mono tabular-nums">{{ market.markPrice ?? '—' }}</span>
        <span class="text-xs text-muted-foreground">{{ $t('futuresTrade.markPrice') }}</span>
        <span class="font-mono tabular-nums">{{ market.maxLeverage }}×</span>
        <span class="text-xs text-muted-foreground">{{ $t('futuresTrade.maxLeverage') }}</span>
        <Badge v-if="market.status === 'HALTED'" variant="destructive">{{ $t('futuresTrade.halted') }}</Badge>
      </template>
    </header>

    <LoadError
      v-if="markets.failure.value && !markets.loaded.value"
      class="area-ch"
      :message="marketsError(markets.failure.value)"
      @retry="markets.refresh"
    />
    <EmptyState
      v-else-if="markets.loaded.value && !market"
      class="area-ch"
      :title="$t('futuresTrade.unknown')"
      :description="$t('futuresTrade.unknownHint', { symbol })"
    />
    <Skeleton v-else-if="!market" class="area-ch h-96 rounded-lg" />

    <template v-else>
      <div class="area-ch min-w-0">
        <CandleChart :symbol="symbol" />
      </div>
      <OrderBookPanel class="area-bk" :symbol="symbol" :scale="scale" :load-snapshot="fetchPerpDepth" />
      <div class="area-fm flex min-w-0 flex-col gap-2">
        <FuturesModeControls :modes="modes" @changed="onModesChanged" />
        <FuturesOrderForm
          v-model:side="side"
          :market="market"
          :funds="funds"
          :position-leverage="positionLeverage"
          :signed-in="true"
          :hedge="modes.hedge.value === true"
          @placed="onPlaced"
        />
        <MarketBrackets :market="market" :settle-code="funds?.code ?? ''" />
      </div>
      <section class="area-bt min-w-0" :aria-label="$t('futuresTrade.positions')">
        <FuturesPositionsTable
          :state="positions"
          :symbol="symbol"
          :settle-code="funds?.code ?? ''"
          :settle-scale="funds?.scale ?? 0"
          :available-minor="funds?.availableMinor ?? 0n"
          :signed-in="true"
        />
      </section>
    </template>

    <div class="mobile-bar" role="group" :aria-label="$t('futuresTrade.form.title')">
      <Button type="button" class="h-10 bg-success text-white hover:bg-success/90" @click="jumpToForm('BUY')">
        {{ $t('futuresTrade.form.side.BUY') }}
      </Button>
      <Button
        type="button"
        class="h-10 bg-destructive text-white hover:bg-destructive/90"
        @click="jumpToForm('SELL')"
      >
        {{ $t('futuresTrade.form.side.SELL') }}
      </Button>
    </div>
  </section>
</template>

<style scoped>
.trade-grid {
  display: grid;
  gap: 6px;
  grid-template-columns: minmax(0, 1fr) 288px 304px;
  grid-template-areas: 'tk tk tk' 'ch bk fm' 'bt bt fm';
  align-items: start;
}
.area-bk {
  grid-area: bk;
}
.area-tk {
  grid-area: tk;
}
.area-ch {
  grid-area: ch;
}
.area-fm {
  grid-area: fm;
}
.area-bt {
  grid-area: bt;
}
.mobile-bar {
  display: none;
}
@media (max-width: 1100px) {
  .trade-grid {
    grid-template-columns: minmax(0, 1fr) 304px;
    grid-template-areas: 'tk tk' 'ch ch' 'bk fm' 'bt bt';
  }
}
@media (max-width: 760px) {
  .trade-grid {
    grid-template-columns: minmax(0, 1fr);
    grid-template-areas: 'tk' 'ch' 'bk' 'fm' 'bt';
  }
}
@media (max-width: 760px) {
  .mobile-bar {
    display: grid;
    position: sticky;
    bottom: 0;
    z-index: 10;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    padding: 8px 0 calc(8px + env(safe-area-inset-bottom, 0px));
    background: var(--background);
  }
}
</style>
