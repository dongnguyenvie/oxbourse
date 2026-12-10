// XUI-3: the zoom a "recent" chart opens with. No `~` import, so `node --test` loads it as is.

/** Fewest and most candles in view: a phone shows the fewest, so each stays readable. */
const MIN_BARS = 40;
const MAX_BARS = 60;
/** The width one candle takes on a chart that has room, in CSS pixels. */
const ROOMY_SPACING = 12;
/** Empty bars right of the newest candle, so a coming time line (the settle) is in view. */
const RIGHT_BARS = 6;

/** Time-scale options for a plot `width` pixels wide. */
export function recentView(width: number): { barSpacing: number; rightOffset: number } {
  const bars = Math.min(MAX_BARS, Math.max(MIN_BARS, Math.floor(width / ROOMY_SPACING)));
  return { barSpacing: Math.max(width, 0) / (bars + RIGHT_BARS), rightOffset: RIGHT_BARS };
}

/**
 * Where `time` falls, in bars from the newest candle (negative before it). A candle is drawn at its
 * centre and covers `step` seconds from its open time, so its open edge is half a bar left.
 */
export function barsFromLast(time: number, lastTime: number, step: number): number {
  return (time - lastTime) / step - 0.5;
}
