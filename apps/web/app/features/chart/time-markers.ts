// XUI-3: dashed vertical lines at moments of time, also ones with no candle yet (a round's settle
// time is in the future), which the library's own markers cannot show.
import type { IChartApi, ISeriesApi, ISeriesPrimitive, Logical, Time } from 'lightweight-charts';
import { barsFromLast } from './chart-zoom';
import type { ChartMarker } from './chart-types';

interface MarkerSource {
  markers: readonly ChartMarker[];
  stepSeconds: number;
  color: string | undefined;
}

/** A series primitive that reads what to draw from `source` on every paint. */
export function createTimeMarkers(source: () => MarkerSource) {
  let chart: IChartApi | null = null;
  let series: ISeriesApi<'Candlestick'> | null = null;
  let redraw: (() => void) | null = null;

  function positions(): { x: number; label: string }[] {
    const data = series?.data() ?? [];
    const last = data.at(-1);
    if (!chart || !last || data.length < 2) return [];
    const scale = chart.timeScale();
    const lastX = scale.logicalToCoordinate((data.length - 1) as Logical);
    const prevX = scale.logicalToCoordinate((data.length - 2) as Logical);
    if (lastX === null || prevX === null) return [];
    const { markers, stepSeconds } = source();
    return markers.map(({ time, label }) => ({
      x: lastX + barsFromLast(time, last.time as number, stepSeconds) * (lastX - prevX),
      label,
    }));
  }

  const primitive: ISeriesPrimitive<Time> = {
    attached(param) {
      chart = param.chart as IChartApi;
      series = param.series as ISeriesApi<'Candlestick'>;
      redraw = param.requestUpdate;
    },
    detached() {
      chart = null;
      series = null;
      redraw = null;
    },
    paneViews: () => [
      {
        renderer: () => ({
          draw: (target) =>
            target.useMediaCoordinateSpace(({ context, mediaSize }) => {
              const { color } = source();
              if (!color) return;
              context.save();
              context.strokeStyle = color;
              context.fillStyle = color;
              context.lineWidth = 1;
              context.setLineDash([4, 4]);
              context.font = '11px sans-serif';
              for (const [row, { x, label }] of positions().entries()) {
                if (x < 0 || x > mediaSize.width) continue;
                context.beginPath();
                context.moveTo(Math.round(x) + 0.5, 0);
                context.lineTo(Math.round(x) + 0.5, mediaSize.height);
                context.stroke();
                // Left of the line when the right of it has no room for the text.
                const fits = x + 4 + context.measureText(label).width <= mediaSize.width;
                context.textAlign = fits ? 'left' : 'right';
                // One row each: two lines a few bars apart would run their labels together.
                context.fillText(label, fits ? x + 4 : x - 4, 14 + row * 14);
              }
              context.restore();
            }),
        }),
      },
    ],
  };

  return Object.assign(primitive, { redraw: () => redraw?.() });
}
