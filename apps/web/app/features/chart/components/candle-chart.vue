<script setup lang="ts">
// XUI-2: a candlestick chart on lightweight-charts (Apache-2.0, its TradingView attribution link
// stays on, see THIRD_PARTY.md). History from `candles`, live candles from the realtime stream
// (XUI-8); the library is loaded in the browser only.
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue';
import { useColorMode } from '#imports';
import { CandlestickChart } from 'lucide-vue-next';
import type {
  CandlestickData,
  HistogramData,
  IChartApi,
  IPriceLine,
  ISeriesApi,
  UTCTimestamp,
} from 'lightweight-charts';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Skeleton } from '~/shared/ui/skeleton';
import { CANDLE_INTERVALS, CANDLE_INTERVAL_MS } from '../chart-types';
import type { CandleInterval, CandleKind, ChartCandle, ChartMarker } from '../chart-types';
import { recentView } from '../chart-zoom';
import { createTimeMarkers } from '../time-markers';
import { useCandleFeed } from '../composables/use-candle-feed';
import { readChartColors } from '../composables/use-chart-colors';
import type { ChartColors } from '../composables/use-chart-colors';

const props = withDefaults(
  defineProps<{
    symbol: string;
    kind?: CandleKind;
    /** Shows the interval switcher; the interval is the model either way. */
    intervals?: readonly CandleInterval[];
    /** A horizontal reference line (the binary open price, XUI-3); null for none. */
    strike?: number | null;
    /** The strike line's label. */
    strikeTitle?: string;
    /** A new view opens on the newest candles, wide enough to read, instead of all of history. */
    recent?: boolean;
    /** Vertical time lines (XUI-3). */
    markers?: readonly ChartMarker[];
  }>(),
  {
    kind: 'market',
    intervals: () => CANDLE_INTERVALS,
    strike: null,
    strikeTitle: '',
    recent: false,
    markers: () => [],
  },
);
const interval = defineModel<CandleInterval>('interval', { default: '1m' });

const errorMessage = useErrorMessage('chart');
const colorMode = useColorMode();
const host = shallowRef<HTMLElement | null>(null);
let chart: IChartApi | null = null;
let candleSeries: ISeriesApi<'Candlestick'> | null = null;
let volumeSeries: ISeriesApi<'Histogram'> | null = null;
let colors: ChartColors | null = null;
let strikeLine: IPriceLine | null = null;
const timeMarkers = createTimeMarkers(() => ({
  markers: props.markers,
  stepSeconds: CANDLE_INTERVAL_MS[interval.value] / 1000,
  color: colors?.text,
}));
/** A new view had no candle to zoom on yet: the first live one does it. */
let unframed = false;
/** Held until the library is loaded, so history that arrives first is not lost. */
let pending: { candles: ChartCandle[]; newView: boolean } | null = null;
/** No candle yet on this symbol and interval: the chart shows its empty state, never a blank pane. */
const empty = ref(false);
/** XUI-31: the symbol, interval and kind of the history on screen; `''` before the first one. */
const drawnView = ref('');
const view = computed(() => `${props.symbol}/${interval.value}/${props.kind}`);
/** Nothing of the asked view is on screen yet: only then may loading or a failure cover the chart. */
const stale = computed(() => drawnView.value !== view.value);

const toCandle = (c: ChartCandle): CandlestickData => ({
  time: c.time as UTCTimestamp,
  open: c.open,
  high: c.high,
  low: c.low,
  close: c.close,
});

const toVolume = (c: ChartCandle): HistogramData => ({
  time: c.time as UTCTimestamp,
  value: c.volume,
  color: `${c.close >= c.open ? colors?.up : colors?.down}`,
});

function showHistory(candles: ChartCandle[], newView = stale.value) {
  drawnView.value = view.value;
  empty.value = candles.length === 0;
  if (!candleSeries || !volumeSeries) {
    pending = { candles, newView };
    return;
  }
  candleSeries.setData(candles.map(toCandle));
  // Index candles carry no volume (MKD-11): an index view has no volume bars at all.
  volumeSeries.setData(props.kind === 'market' ? candles.map(toVolume) : []);
  // A refetch of the same view (a reconnect) keeps the member's zoom and scroll.
  if (newView) frame(candles.length);
}

function frame(count: number) {
  unframed = count === 0;
  if (!chart || !host.value) return;
  chart.applyOptions({ timeScale: { secondsVisible: interval.value.endsWith('s') } });
  const timeScale = chart.timeScale();
  if (!props.recent) {
    timeScale.fitContent();
    return;
  }
  const axis = chart.priceScale('right').width() || 64;
  const view = recentView(host.value.clientWidth - axis);
  timeScale.applyOptions(view);
  timeScale.scrollToPosition(view.rightOffset, false);
}

function showCandle(candle: ChartCandle) {
  empty.value = false;
  candleSeries?.update(toCandle(candle));
  if (props.kind === 'market') volumeSeries?.update(toVolume(candle));
  if (unframed && candleSeries) frame(1);
}

const { loading, failure, refresh, indexFilled } = useCandleFeed(
  { symbol: () => props.symbol, interval: () => interval.value, kind: () => props.kind },
  { onHistory: showHistory, onCandle: showCandle },
);

function applyStrike() {
  if (!candleSeries) return;
  if (strikeLine && props.strike !== null) {
    strikeLine.applyOptions({ price: props.strike, title: props.strikeTitle });
    return;
  }
  if (strikeLine) candleSeries.removePriceLine(strikeLine);
  strikeLine = null;
  if (props.strike === null) return;
  strikeLine = candleSeries.createPriceLine({
    price: props.strike,
    // the library's own colour until the theme tokens are read (ENG-140)
    ...(colors && { color: colors.text }),
    lineWidth: 1,
    lineStyle: 2,
    axisLabelVisible: true,
    title: props.strikeTitle,
  });
}

watch(() => [props.strike, props.strikeTitle] as const, applyStrike);
watch(
  () => props.markers,
  () => timeMarkers.redraw(),
);

function applyColors() {
  if (!host.value || !chart || !candleSeries) return;
  colors = readChartColors(host.value);
  chart.applyOptions({
    layout: { background: { color: colors.background }, textColor: colors.text },
    grid: { vertLines: { color: colors.grid }, horzLines: { color: colors.grid } },
    rightPriceScale: { borderColor: colors.grid },
    timeScale: { borderColor: colors.grid },
  });
  candleSeries.applyOptions({
    upColor: colors.up,
    downColor: colors.down,
    borderVisible: false,
    wickUpColor: colors.up,
    wickDownColor: colors.down,
  });
}

onMounted(async () => {
  const { createChart, CandlestickSeries, HistogramSeries } = await import('lightweight-charts');
  if (!host.value) return;
  // `attributionLogo` stays on: the library's licence asks for the TradingView notice.
  chart = createChart(host.value, {
    autoSize: true,
    layout: { attributionLogo: true },
    timeScale: { timeVisible: true, secondsVisible: false },
  });
  candleSeries = chart.addSeries(CandlestickSeries);
  volumeSeries = chart.addSeries(HistogramSeries, {
    priceFormat: { type: 'volume' },
    priceScaleId: 'volume',
    // An overlay scale's axis tag is not moved out of the way of the price tags, so it has none.
    lastValueVisible: false,
    priceLineVisible: false,
  });
  chart.priceScale('volume').applyOptions({ scaleMargins: { top: 0.8, bottom: 0 } });
  candleSeries.attachPrimitive(timeMarkers);
  applyColors();
  applyStrike();
  if (pending) {
    showHistory(pending.candles, pending.newView);
    pending = null;
  }
});

watch(
  () => colorMode.value,
  () => applyColors(),
  { flush: 'post' },
);

onBeforeUnmount(() => {
  chart?.remove();
  chart = null;
  candleSeries = null;
  volumeSeries = null;
  strikeLine = null;
});
</script>

<template>
  <div class="flex flex-col overflow-hidden rounded-lg border border-border bg-card">
    <div class="flex flex-wrap items-center justify-between gap-2 border-b border-border px-3 py-1.5">
      <span class="text-13 font-semibold">{{ symbol }}</span>
      <div class="flex gap-0.5" role="group" :aria-label="$t('chart.interval')">
        <button
          v-for="item in intervals"
          :key="item"
          type="button"
          class="num h-8 min-w-9 rounded-sm px-2 text-13 font-medium transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring"
          :class="
            item === interval ? 'bg-secondary text-link' : 'text-muted-foreground hover:text-foreground'
          "
          :aria-pressed="item === interval"
          @click="interval = item"
        >
          {{ $t(`chart.intervals.${item}`) }}
        </button>
      </div>
    </div>
    <div class="relative h-80 w-full overflow-hidden lg:h-96">
      <div ref="host" class="size-full" role="img" :aria-label="$t('chart.label', { symbol })" />
      <Skeleton v-if="loading && stale" class="absolute inset-0 z-10 rounded-none" />
      <div
        v-else-if="failure && stale"
        class="absolute inset-0 z-10 flex flex-col items-center justify-center gap-3 bg-card p-4 text-center"
      >
        <SharedFormError center :message="errorMessage(failure)" />
        <Button type="button" size="sm" variant="outline" @click="refresh()">{{ $t('chart.retry') }}</Button>
      </div>
      <div
        v-else-if="empty && !stale"
        class="absolute inset-0 z-10 flex flex-col items-center justify-center gap-1 bg-card p-4 text-center"
      >
        <CandlestickChart class="size-8 text-muted-foreground" aria-hidden="true" />
        <p class="font-semibold">{{ $t('chart.empty') }}</p>
        <p class="text-13 text-muted-foreground">{{ $t('chart.emptyHint') }}</p>
      </div>
    </div>
    <p v-if="!stale && indexFilled" class="px-3 py-1 text-xs text-muted-foreground">
      {{ $t('chart.indexFill') }}
    </p>
  </div>
</template>
