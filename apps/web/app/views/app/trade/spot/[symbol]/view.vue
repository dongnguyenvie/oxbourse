<script setup lang="ts">
import { computed, onMounted, ref, toRef, watch } from 'vue';
import { navigateTo, useHead, useI18n } from '#imports';
import { toDisplay } from '@repo/core';
import { useRealtimeEvent } from '~/core/api/realtime';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { ROUTES } from '~/core/navigation/routes';
import { CandleChart } from '~/features/chart';
import { OrderBookPanel, RecentTradesPanel, useTicker } from '~/features/spot-market';
import {
  SpotOrderForm,
  SpotOrdersTabs,
  fetchDepthSnapshot,
  useSpotMarkets,
  useSpotOrders,
  type AssetFunds,
  type OrderSide,
  type TradeBalanceRow,
} from '~/features/spot-trade';
import { useWallet } from '~/features/wallet';
import EmptyState from '~/shared/components/empty-state.vue';
import LoadError from '~/shared/components/load-error.vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Skeleton } from '~/shared/ui/skeleton';

/**
 * XUI-4: the spot screen. Trade grid `[chart 1fr | book 288 | form 304]` with the order tabs
 * under the chart (mockup README); at 1100px the book and the form share a row under the chart,
 * under 760px it is one column with a sticky buy / sell bar that jumps to the form.
 */
const props = defineProps<{ symbol: string }>();

const { t } = useI18n();
const marketsError = useErrorMessage('spotTrade');
const markets = useSpotMarkets();
const wallet = useWallet();
const orders = useSpotOrders(() => props.symbol);
const side = ref<OrderSide>('BUY');
// The header price follows `ticker.<symbol>` (MKD-25); the REST price shows until the first frame.

const market = computed(() => markets.market(props.symbol));
const scale = computed(() => ({
  tickSize: market.value?.tickSize ?? '1',
  lotSize: market.value?.stepSize ?? '1',
}));
const ticker = useTicker(toRef(props, 'symbol'), scale);

function fundsOf(assetId: string | undefined): AssetFunds | null {
  const asset = wallet.assets.value.find((a) => a.id === assetId);
  if (!asset) return null;
  return { code: asset.code, scale: asset.scale, availableMinor: wallet.availableMinor(asset.id, 'spot') };
}
const base = computed(() => fundsOf(market.value?.baseAssetId));
const quote = computed(() => fundsOf(market.value?.quoteAssetId));
const assetCodes = computed(() => Object.fromEntries(wallet.assets.value.map((a) => [a.id, a.code])));
// The form's price prefill follows the live ticker too (XUI-4, XUI-8).
const tradeMarket = computed(() =>
  market.value && ticker.last.value ? { ...market.value, lastPrice: ticker.last.value } : market.value,
);

const balances = computed<TradeBalanceRow[]>(() => {
  const ids = [market.value?.baseAssetId, market.value?.quoteAssetId];
  return ids.flatMap((id) => {
    const asset = wallet.assets.value.find((a) => a.id === id);
    if (!asset) return [];
    const row = wallet.rows.value.find((r) => r.assetId === asset.id && r.walletType === 'spot');
    return [
      {
        code: asset.code,
        available: row?.available ?? toDisplay(0n, asset.scale),
        locked: row?.locked ?? toDisplay(0n, asset.scale),
      },
    ];
  });
});

useHead({ title: () => t('spotTrade.title', { symbol: props.symbol }) });
onMounted(() => {
  void markets.refresh();
  void wallet.refresh();
});
// Fills and cancels change what is available: the balances follow the lists.
watch(
  () => [orders.open.value.rows.length, orders.trades.value.rows.length],
  () => void wallet.refresh(),
);

// The private `balances` frame (SPT-29) reloads the balances tab at once.
useRealtimeEvent(
  'balances',
  () => void wallet.refresh(),
  () => void wallet.refresh(),
);

function onPlaced() {
  void orders.refresh();
  void wallet.refresh();
}
function pickMarket(value: unknown) {
  if (typeof value === 'string' && value !== props.symbol) {
    void navigateTo(ROUTES.app.tradeSpotDetail(value));
  }
}
function jumpToForm(next: OrderSide) {
  side.value = next;
  document.getElementById('spot-order-form')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
}
</script>

<template>
  <section class="trade-grid px-2 py-2 md:px-4">
    <header
      class="area-tk flex flex-wrap items-center gap-3 rounded-lg border border-border bg-card px-3 py-2"
    >
      <Select :model-value="symbol" @update:model-value="pickMarket">
        <SelectTrigger class="h-8 w-40 font-mono font-semibold" :aria-label="$t('spotTrade.market')">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem v-for="s in markets.symbols.value" :key="s" :value="s">{{ s }}</SelectItem>
          <SelectItem v-if="!markets.symbols.value.includes(symbol)" :value="symbol">{{ symbol }}</SelectItem>
        </SelectContent>
      </Select>
      <template v-if="market">
        <span class="font-mono text-lg font-semibold tabular-nums">{{
          ticker.last.value ?? market.lastPrice ?? '—'
        }}</span>
        <span class="text-xs text-muted-foreground">{{ $t('spotTrade.lastPrice') }}</span>
        <Badge v-if="market.status === 'HALTED'" variant="destructive">{{ $t('spotTrade.halted') }}</Badge>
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
      :title="$t('spotTrade.unknown')"
      :description="$t('spotTrade.unknownHint', { symbol })"
    />
    <Skeleton v-else-if="!market" class="area-ch h-96 rounded-lg" />

    <template v-else>
      <div class="area-ch min-w-0">
        <CandleChart :symbol="symbol" />
      </div>
      <OrderBookPanel class="area-bk" :symbol="symbol" :scale="scale" :load-snapshot="fetchDepthSnapshot" />
      <div class="area-fm flex min-w-0 flex-col gap-2">
        <SpotOrderForm
          v-model:side="side"
          :market="tradeMarket ?? market"
          :base="base"
          :quote="quote"
          :signed-in="true"
          @placed="onPlaced"
        />
        <RecentTradesPanel :symbol="symbol" :scale="scale" />
      </div>
      <SpotOrdersTabs
        class="area-bt"
        :orders="orders"
        :balances="balances"
        :asset-codes="assetCodes"
        :signed-in="true"
      />
    </template>

    <div class="mobile-bar" role="group" :aria-label="$t('spotTrade.form.title')">
      <Button
        type="button"
        class="h-10 bg-success text-success-foreground hover:bg-success/90"
        @click="jumpToForm('BUY')"
      >
        {{ $t('spotTrade.form.side.BUY') }}
      </Button>
      <Button
        type="button"
        class="h-10 bg-destructive text-destructive-foreground hover:bg-destructive/90"
        @click="jumpToForm('SELL')"
      >
        {{ $t('spotTrade.form.side.SELL') }}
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
.area-tk {
  grid-area: tk;
}
.area-ch {
  grid-area: ch;
}
.area-bk {
  grid-area: bk;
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
