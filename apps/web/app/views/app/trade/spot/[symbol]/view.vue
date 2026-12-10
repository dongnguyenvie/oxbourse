<script setup lang="ts">
import { computed, onMounted, ref, toRef, watch } from 'vue';
import { useHead, useI18n } from '#imports';
import { formatAssetAmount, formatDecimal } from '~/shared/utils/format-amount';
import { useRealtimeEvent } from '~/core/api/realtime';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { CandleChart } from '~/features/chart';
import { OrderBookPanel, RecentTradesPanel, useIndexPrice, useTicker } from '~/features/spot-market';
import {
  MarketPicker,
  SpotOrderForm,
  SpotOrdersTabs,
  fetchDepthSnapshot,
  splitSymbol,
  useSpotMarkets,
  useSpotOrders,
  type AssetFunds,
  type OrderSide,
  type TradeBalanceRow,
} from '~/features/spot-trade';
import { useWallet } from '~/features/wallet';
import EmptyState from '~/shared/components/empty-state.vue';
import LoadError from '~/shared/components/load-error.vue';
import MarketStats24h from '~/shared/components/market-stats-24h.vue';
import TradeOrderSheet from '~/shared/components/trade-order-sheet.vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Skeleton } from '~/shared/ui/skeleton';
import { DIRECTION_CLASS, formatChangePct } from '~/shared/utils/change-pct';

/**
 * XUI-4: the spot screen. Trade grid `[chart 1fr | book 288 | form 304]` with the order tabs
 * under the chart and the market trades under the form; at 1100px the book and the form share a
 * row under the chart, under 760px it is one column where tabs pick the chart, the book or the
 * trades, and the order form opens in a bottom sheet from a sticky buy / sell bar
 * (web-shell *Trade screen*).
 */
const props = defineProps<{ symbol: string }>();

const { t } = useI18n();
const marketsError = useErrorMessage('spotTrade');
const markets = useSpotMarkets();
const wallet = useWallet();
const orders = useSpotOrders(() => props.symbol);
const side = ref<OrderSide>('BUY');
/** The phone's order sheet. */
const ordering = ref(false);
const market = computed(() => markets.market(props.symbol));
const scale = computed(() => ({
  tickSize: market.value?.tickSize ?? '1',
  lotSize: market.value?.stepSize ?? '1',
}));
const ticker = useTicker(toRef(props, 'symbol'), scale);
const indexPrice = useIndexPrice(toRef(props, 'symbol'), scale);
// XUI-4: the header follows `ticker.<symbol>` (MKD-25), the REST price until its first frame, and
// the index price while the market has not traded.
const lastPrice = computed(() => ticker.last.value ?? market.value?.lastPrice ?? null);
const showsIndex = computed(() => lastPrice.value === null && indexPrice.value !== null);
/** XUI-31: the header price keeps the tick's decimals, so a trailing zero never changes its width. */
const headerPrice = computed(() => {
  const places = scale.value.tickSize.split('.')[1]?.length ?? 0;
  return formatDecimal(lastPrice.value ?? indexPrice.value, { decimals: places, minDecimals: places });
});
const change = computed(() => formatChangePct(market.value?.stats24h?.priceChangePct ?? null));
/** The panel the mobile tabs show (under 760px); wider screens show all three. */
const PANELS = ['chart', 'book', 'trades'] as const;
const panel = ref<(typeof PANELS)[number]>('chart');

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
        available: row?.available ?? formatAssetAmount(0n, asset.scale, asset.code),
        locked: row?.locked ?? formatAssetAmount(0n, asset.scale, asset.code),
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
  ordering.value = false;
  void orders.refresh();
  void wallet.refresh();
}
function openOrder(next: OrderSide) {
  side.value = next;
  ordering.value = true;
}
</script>

<template>
  <section class="trade-grid">
    <header class="area-tk flex flex-wrap items-center gap-x-6 gap-y-1 rounded-lg bg-card px-2 py-1.5">
      <MarketPicker :symbol="symbol" :markets="markets.markets.value" />
      <template v-if="market">
        <div class="flex min-w-[10ch] flex-col text-xl">
          <span
            class="num text-xl leading-tight font-bold"
            :class="change ? DIRECTION_CLASS[change.direction] : ''"
            data-testid="spot-last-price"
            >{{ headerPrice }}</span
          >
          <span class="text-2xs text-muted-foreground">{{
            showsIndex ? $t('spotTrade.indexPrice') : $t('spotTrade.lastPrice')
          }}</span>
        </div>
        <MarketStats24h :stats="market.stats24h" :base="splitSymbol(symbol).base" />
        <Badge v-if="market.status === 'HALTED'" variant="destructive">{{ $t('spotTrade.halted') }}</Badge>
      </template>
    </header>

    <div
      class="area-tb mobile-tabs border-b border-border bg-card px-3"
      role="tablist"
      :aria-label="$t('spotTrade.panels.label')"
    >
      <button
        v-for="item in PANELS"
        :key="item"
        type="button"
        role="tab"
        class="-mb-px min-h-11 border-b-2 px-1 text-sm font-semibold outline-none focus-visible:ring-2 focus-visible:ring-ring"
        :class="
          panel === item ? 'border-primary text-foreground' : 'border-transparent text-muted-foreground'
        "
        :aria-selected="panel === item"
        @click="panel = item"
      >
        {{ $t(`spotTrade.panels.${item}`) }}
      </button>
    </div>

    <LoadError
      v-if="markets.failure.value && !markets.loaded.value"
      class="area-ch rounded-lg bg-card"
      :message="marketsError(markets.failure.value)"
      @retry="markets.refresh"
    />
    <EmptyState
      v-else-if="markets.loaded.value && !market"
      class="area-ch rounded-lg bg-card"
      :title="$t('spotTrade.unknown')"
      :description="$t('spotTrade.unknownHint', { symbol })"
    />
    <Skeleton v-else-if="!market" class="area-ch h-96 rounded-lg" />

    <template v-else>
      <div class="area-ch min-w-0" :class="{ 'mobile-off': panel !== 'chart' }">
        <CandleChart :symbol="symbol" />
      </div>
      <OrderBookPanel
        class="area-bk"
        :class="{ 'mobile-off': panel !== 'book' }"
        :symbol="symbol"
        :scale="scale"
        :load-snapshot="fetchDepthSnapshot"
      />
      <div class="area-fm flex min-w-0 flex-col">
        <TradeOrderSheet v-model:open="ordering" :title="$t('spotTrade.form.title')">
          <SpotOrderForm
            v-model:side="side"
            :market="tradeMarket ?? market"
            :base="base"
            :quote="quote"
            :signed-in="true"
            @placed="onPlaced"
          />
        </TradeOrderSheet>
      </div>
      <RecentTradesPanel
        class="area-tr"
        :class="{ 'mobile-off': panel !== 'trades' }"
        :symbol="symbol"
        :scale="scale"
      />
      <SpotOrdersTabs
        class="area-bt"
        :orders="orders"
        :balances="balances"
        :asset-codes="assetCodes"
        :signed-in="true"
      />
    </template>

    <div v-if="market" class="area-mb mobile-bar" role="group" :aria-label="$t('spotTrade.form.title')">
      <Button type="button" variant="buy" aria-haspopup="dialog" @click="openOrder('BUY')">
        {{ $t('spotTrade.form.side.BUY') }}
      </Button>
      <Button type="button" variant="sell" aria-haspopup="dialog" @click="openOrder('SELL')">
        {{ $t('spotTrade.form.side.SELL') }}
      </Button>
    </div>
  </section>
</template>

<style scoped>
.trade-grid {
  display: grid;
  gap: 4px;
  grid-template-columns: minmax(0, 1fr) 288px 304px;
  grid-template-areas: 'tk tk tk' 'ch bk fm' 'bt bt tr';
  align-items: start;
}
.area-tk {
  grid-area: tk;
}
.area-tb {
  grid-area: tb;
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
.area-tr {
  grid-area: tr;
}
.area-bt {
  grid-area: bt;
}
.area-mb {
  grid-area: mb;
}
.mobile-tabs,
.mobile-bar {
  display: none;
}
@media (max-width: 1100px) {
  .trade-grid {
    grid-template-columns: minmax(0, 1fr) 304px;
    grid-template-areas: 'tk tk' 'ch ch' 'bk fm' 'bt tr';
  }
}
@media (max-width: 760px) {
  .trade-grid {
    grid-template-columns: minmax(0, 1fr);
    grid-template-areas: 'tk' 'tb' 'ch' 'bk' 'tr' 'bt' 'mb';
  }
  .mobile-tabs {
    display: flex;
    gap: 20px;
  }
  .area-fm,
  .mobile-off {
    display: none;
  }
  .mobile-bar {
    display: grid;
    position: sticky;
    /* above the member app's bottom tab bar (h-16 plus the home-indicator inset) */
    bottom: calc(4rem + env(safe-area-inset-bottom, 0px));
    z-index: 10;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    padding: 8px 0;
    background: var(--background);
  }
}
</style>
