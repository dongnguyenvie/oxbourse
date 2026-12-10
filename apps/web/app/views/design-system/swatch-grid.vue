<script setup lang="ts">
// Token viewer — inline style var() is intentional here (dynamic token names
// can't be expressed as static Tailwind classes). App code must NOT do this.
const pairedSwatches = [
  { token: 'background', fg: 'foreground' },
  { token: 'card', fg: 'card-foreground' },
  { token: 'popover', fg: 'popover-foreground' },
  { token: 'primary', fg: 'primary-foreground' },
  { token: 'secondary', fg: 'secondary-foreground' },
  { token: 'muted', fg: 'muted-foreground' },
  { token: 'accent', fg: 'accent-foreground' },
  { token: 'destructive', fg: 'destructive-foreground' },
  { token: 'success', fg: 'success-foreground' },
  { token: 'warning', fg: 'warning-foreground' },
  { token: 'info', fg: 'info-foreground' },
] as const;

const plainSwatches = ['border', 'input', 'ring', 'link', 'up', 'down'] as const;
const chartSwatches = ['chart-1', 'chart-2', 'chart-3', 'chart-4', 'chart-5'] as const;
const sidebarSwatches = ['sidebar', 'sidebar-primary', 'sidebar-accent'] as const;
</script>

<template>
  <div class="space-y-3">
    <div class="grid grid-cols-3 gap-2 sm:grid-cols-4">
      <div
        v-for="s in pairedSwatches"
        :key="s.token"
        class="flex h-14 flex-col justify-between rounded-md border border-border p-1.5"
        :style="{ background: `var(--${s.token})`, color: `var(--${s.fg})` }"
      >
        <span class="text-3xs font-semibold leading-tight">{{ s.token }}</span>
        <span class="text-4xs opacity-80">Aa 4.5:1</span>
      </div>
    </div>

    <div class="flex flex-wrap gap-2">
      <div
        v-for="t in [...plainSwatches, ...chartSwatches, ...sidebarSwatches]"
        :key="t"
        class="flex items-center gap-1.5 rounded-md border border-border px-1.5 py-1"
      >
        <span class="size-4 rounded-sm" :style="{ background: `var(--${t})` }" />
        <span class="text-3xs text-muted-foreground">{{ t }}</span>
      </div>
    </div>
  </div>
</template>
