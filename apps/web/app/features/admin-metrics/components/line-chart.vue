<script setup lang="ts">
import { computed, ref } from 'vue';

/** A small dependency-free line chart (ADM-47): one line per series, hover shows the day's values. */
export interface ChartLine {
  key: string;
  label: string;
  values: number[];
}

const props = defineProps<{
  dates: string[];
  lines: ChartLine[];
  formatValue: (value: number) => string;
  formatDay: (date: string) => string;
}>();

const COLORS = ['var(--chart-1)', 'var(--chart-2)', 'var(--chart-3)', 'var(--chart-4)', 'var(--chart-5)'];
const WIDTH = 600;
const HEIGHT = 160;
const PAD = { top: 8, right: 8, bottom: 4, left: 8 };

const max = computed(() => Math.max(1, ...props.lines.flatMap((line) => line.values)));
const x = (index: number) =>
  PAD.left +
  (props.dates.length <= 1 ? 0 : (index / (props.dates.length - 1)) * (WIDTH - PAD.left - PAD.right));
const y = (value: number) => PAD.top + (1 - value / max.value) * (HEIGHT - PAD.top - PAD.bottom);

const paths = computed(() =>
  props.lines.map((line, i) => ({
    key: line.key,
    label: line.label,
    color: COLORS[i % COLORS.length],
    d: line.values
      .map((value, index) => `${index ? 'L' : 'M'}${x(index).toFixed(1)},${y(value).toFixed(1)}`)
      .join(' '),
  })),
);

const hover = ref<number | null>(null);
function onMove(event: PointerEvent) {
  const box = (event.currentTarget as SVGElement).getBoundingClientRect();
  const ratio = (event.clientX - box.left) / box.width;
  const plot = (ratio * WIDTH - PAD.left) / (WIDTH - PAD.left - PAD.right);
  hover.value = Math.min(props.dates.length - 1, Math.max(0, Math.round(plot * (props.dates.length - 1))));
}
</script>

<template>
  <div class="space-y-2">
    <div class="relative">
      <svg
        :viewBox="`0 0 ${WIDTH} ${HEIGHT}`"
        preserveAspectRatio="none"
        class="h-40 w-full touch-none"
        role="img"
        @pointermove="onMove"
        @pointerleave="hover = null"
      >
        <line
          :x1="PAD.left"
          :x2="WIDTH - PAD.right"
          :y1="y(0)"
          :y2="y(0)"
          class="stroke-border"
          stroke-width="1"
          vector-effect="non-scaling-stroke"
        />
        <line
          :x1="PAD.left"
          :x2="WIDTH - PAD.right"
          :y1="y(max)"
          :y2="y(max)"
          class="stroke-border"
          stroke-dasharray="4 4"
          stroke-width="1"
          vector-effect="non-scaling-stroke"
        />
        <line
          v-if="hover !== null"
          :x1="x(hover)"
          :x2="x(hover)"
          :y1="PAD.top"
          :y2="HEIGHT - PAD.bottom"
          class="stroke-muted-foreground/50"
          stroke-width="1"
          vector-effect="non-scaling-stroke"
        />
        <path
          v-for="path in paths"
          :key="path.key"
          :d="path.d"
          fill="none"
          :stroke="path.color"
          stroke-width="2.5"
          stroke-linejoin="round"
          vector-effect="non-scaling-stroke"
        />
      </svg>
      <span class="pointer-events-none absolute top-0 left-1 text-3xs text-muted-foreground tabular-nums">{{
        formatValue(max)
      }}</span>
      <div
        v-if="hover !== null"
        class="pointer-events-none absolute top-2 z-10 min-w-32 rounded-md border border-border bg-popover px-2 py-1 text-xs shadow-sm"
        :class="hover > dates.length / 2 ? 'left-2' : 'right-2'"
      >
        <p class="font-medium">{{ formatDay(dates[hover]!) }}</p>
        <p v-for="path in paths" :key="path.key" class="flex items-center justify-between gap-3">
          <span class="flex items-center gap-1.5"
            ><span class="size-2 rounded-full" :style="{ background: path.color }" />{{ path.label }}</span
          >
          <span class="tabular-nums">{{
            formatValue(lines.find((line) => line.key === path.key)!.values[hover] ?? 0)
          }}</span>
        </p>
      </div>
    </div>
    <div class="flex justify-between text-3xs text-muted-foreground">
      <span>{{ dates.length ? formatDay(dates[0]!) : '' }}</span>
      <span>{{ dates.length ? formatDay(dates[dates.length - 1]!) : '' }}</span>
    </div>
    <div v-if="lines.length > 1" class="flex flex-wrap gap-x-3 gap-y-1 text-xs text-muted-foreground">
      <span v-for="path in paths" :key="path.key" class="flex items-center gap-1.5">
        <span class="size-2 rounded-full" :style="{ background: path.color }" />{{ path.label }}
      </span>
    </div>
  </div>
</template>
