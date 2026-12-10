/**
 * Public API of the "chart" feature (R4, ENG-458): the only entry point for code outside
 * this folder. Import from '~/features/chart', never from a file inside it. Add an export when
 * another feature, a view or a layout needs it.
 */
export { default as CandleChart } from './components/candle-chart.vue';
export { CANDLE_INTERVALS } from './chart-types';
export type { CandleInterval, CandleKind, ChartCandle, ChartMarker } from './chart-types';
