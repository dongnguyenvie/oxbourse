/**
 * The chart paints on a canvas, which cannot read CSS variables: the Tier 2 tokens are resolved
 * to colours through probe elements carrying the utilities (ENG-140), again when the theme flips.
 */
export interface ChartColors {
  up: string;
  down: string;
  text: string;
  grid: string;
  background: string;
}

const PROBES: Record<keyof ChartColors, [prop: 'color' | 'backgroundColor', cls: string]> = {
  up: ['color', 'text-success'],
  down: ['color', 'text-destructive'],
  text: ['color', 'text-muted-foreground'],
  grid: ['backgroundColor', 'bg-border'],
  background: ['backgroundColor', 'bg-card'],
};

export function readChartColors(host: HTMLElement): ChartColors {
  const out = {} as ChartColors;
  for (const [key, [prop, cls]] of Object.entries(PROBES) as [
    keyof ChartColors,
    (typeof PROBES)[keyof ChartColors],
  ][]) {
    const probe = document.createElement('span');
    probe.className = cls;
    probe.hidden = true;
    host.appendChild(probe);
    out[key] = getComputedStyle(probe)[prop];
    probe.remove();
  }
  return out;
}
