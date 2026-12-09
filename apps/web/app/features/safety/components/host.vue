<script setup lang="ts">
import { emitAppEvent } from '~/core/events/app-events';
import { useSafety } from '../composables/use-safety';
import type { SafetyTarget } from '../safety-types';
import { computed, ref, watch } from 'vue';
import { navigateTo } from '#imports';
import SafetyBlockDialog from './block-dialog.vue';
import SafetyReportDialog from './report-dialog.vue';

/**
 * The block and report dialogs, mounted once in the app layout (WEB-67).
 * Once the API has blocked (a report blocks too, SAF-10), the person leaves
 * every list of this tab at once (SAF-3): lists drop them through
 * `useSafety().blocked`, `user.blocked` takes their conversation out of the
 * inbox, and the page that opened the dialog is left for `target.leaveTo`.
 */
const safety = useSafety();

// Kept through the closing animation, after `dialog` is cleared.
const target = ref<SafetyTarget | null>(null);
watch(safety.dialog, (dialog) => {
  if (dialog) target.value = dialog.target;
});

function openModel(kind: 'block' | 'report') {
  return computed({
    get: () => safety.dialog.value?.kind === kind,
    set: (open) => {
      if (!open) safety.close();
    },
  });
}
const blockOpen = openModel('block');
const reportOpen = openModel('report');

function evict() {
  const gone = target.value;
  if (!gone) return;
  safety.markBlocked(gone.userId);
  emitAppEvent('user.blocked', { userId: gone.userId });
  if (gone.leaveTo) void navigateTo(gone.leaveTo, { replace: true });
}
</script>

<template>
  <template v-if="target">
    <SafetyBlockDialog v-model:open="blockOpen" :target="target" @blocked="evict" />
    <SafetyReportDialog v-model:open="reportOpen" :target="target" @blocked="evict" />
  </template>
</template>
