<script setup lang="ts">
// XUI-2: a candlestick chart on lightweight-charts (Apache-2.0, its TradingView attribution link
// stays on, see THIRD_PARTY.md). History from `candles`, live candles from the realtime stream
// (XUI-8); the library is loaded in the browser only.
import { onBeforeUnmount, onMounted, shallowRef, watch } from 'vue';
import { useColorMode } from '#imports';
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
import { CANDLE_INTERVALS } from '../chart-types';
import type { CandleInterval, CandleKind, ChartCandle } from '../chart-types';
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
  }>(),
  { kind: 'market', intervals: () => CANDLE_INTERVALS, strike: null, strikeTitle: '' },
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
/** Held until the library is loaded, so history that arrives first is not lost. */
let pending: { candles: ChartCandle[]; kind: CandleKind } | null = null;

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

function showHistory(candles: ChartCandle[], kind: CandleKind) {
  if (!candleSeries || !volumeSeries) {
    pending = { candles, kind };
    return;
  }
  candleSeries.setData(candles.map(toCandle));
  // Index candles carry no volume (MKD-11): the volume bars show for market candles only.
  volumeSeries.setData(kind === 'market' ? candles.map(toVolume) : []);
  chart?.timeScale().fitContent();
}

function showCandle(candle: ChartCandle, kind: CandleKind) {
  candleSeries?.update(toCandle(candle));
  if (kind === 'market') volumeSeries?.update(toVolume(candle));
}

const { loading, failure, refresh, shownKind } = useCandleFeed(
  { symbol: () => props.symbol, interval: () => interval.value, kind: () => props.kind },
  { onHistory: showHistory, onCandle: showCandle },
);

function applyStrike() {
  if (!candleSeries) return;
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
  });
  chart.priceScale('volume').applyOptions({ scaleMargins: { top: 0.8, bottom: 0 } });
  applyColors();
  applyStrike();
  if (pending) {
    showHistory(pending.candles, pending.kind);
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
  <div class="flex flex-col gap-2">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <span class="font-mono text-13 font-semibold">{{ symbol }}</span>
      <div class="flex gap-1" role="group" :aria-label="$t('chart.interval')">
        <Button
          v-for="item in intervals"
          :key="item"
          type="button"
          size="sm"
          :variant="item === interval ? 'default' : 'ghost'"
          :aria-pressed="item === interval"
          @click="interval = item"
        >
          {{ $t(`chart.intervals.${item}`) }}
        </Button>
      </div>
    </div>
    <div class="relative h-80 w-full overflow-hidden rounded-lg border border-border bg-card">
      <div ref="host" class="size-full" role="img" :aria-label="$t('chart.label', { symbol })" />
      <Skeleton v-if="loading" class="absolute inset-0" />
    </div>
    <p v-if="!loading && shownKind !== kind" class="text-xs text-muted-foreground">
      {{ $t('chart.indexUntilFirstTrade') }}
    </p>
    <div v-if="failure" class="flex items-center justify-between gap-2">
      <SharedFormError :message="errorMessage(failure)" />
      <Button type="button" size="sm" variant="outline" @click="refresh()">{{ $t('chart.retry') }}</Button>
    </div>
  </div>
</template>
