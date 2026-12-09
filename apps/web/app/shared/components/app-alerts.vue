<script setup lang="ts">
import { storeToRefs } from 'pinia';
import { CheckCircle2, CircleAlert, Info, TriangleAlert, X } from 'lucide-vue-next';
import type { AlertStatus } from '~/core/shell/alerts-store';
import { useAlertsStore } from '~/core/shell/alerts-store';

/**
 * The alert stack — mounted once per layout, teleported to <body> so no
 * transformed/overflowing ancestor can clip it. Renders whatever
 * `pushAlert(...)` enqueued; each alert times itself out in the store.
 */
const store = useAlertsStore();
const { alerts } = storeToRefs(store);

const ICONS: Record<AlertStatus, unknown> = {
  success: CheckCircle2,
  error: CircleAlert,
  info: Info,
  warning: TriangleAlert,
};

/**
 * Solid fills, deliberately: a toast floats over arbitrary content, so a
 * translucent wash lets whatever sits underneath bleed through and fight the
 * message.
 */
const TONES: Record<AlertStatus, string> = {
  success: 'border-success/50 bg-success text-success-foreground',
  error: 'border-destructive/50 bg-destructive text-destructive-foreground',
  info: 'border-info/50 bg-info text-info-foreground',
  warning: 'border-warning/50 bg-warning text-warning-foreground',
};
</script>

<template>
  <Teleport to="body">
    <!-- aria-live: pushed alerts are announced without stealing focus. -->
    <div class="pointer-events-none fixed right-4 top-4 z-[100] flex w-80 flex-col gap-2" aria-live="polite">
      <TransitionGroup
        enter-active-class="transition duration-200 ease-out"
        enter-from-class="translate-x-4 opacity-0"
        leave-active-class="transition duration-150 ease-in"
        leave-to-class="opacity-0"
      >
        <div
          v-for="alert in alerts"
          :key="alert.id"
          class="pointer-events-auto flex items-start gap-2.5 rounded-xl border p-3 text-sm shadow-lg"
          :class="TONES[alert.status]"
          role="status"
        >
          <component :is="ICONS[alert.status]" class="mt-0.5 size-4 shrink-0" />
          <p class="min-w-0 flex-1 break-words">{{ alert.message }}</p>
          <button
            type="button"
            class="shrink-0 rounded p-0.5 opacity-70 transition-opacity hover:opacity-100"
            :aria-label="$t('common.dismiss')"
            @click="store.dismiss(alert.id)"
          >
            <X class="size-3.5" />
          </button>
        </div>
      </TransitionGroup>
    </div>
  </Teleport>
</template>
