<script setup lang="ts">
import { PermissionKey } from '@repo/core';
import { EyeOff, Flag, Gavel, Hand, ShieldAlert } from 'lucide-vue-next';
import { NuxtLink } from '#components';
import { ROUTES } from '~/core/navigation/routes';
import { useAdminPermissions } from '~/features/admin';
import { fetchQueueCounts, type QueueCounts, openReportCount, useQueueAge } from '~/features/admin-queues';
import { computed, onMounted, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import SharedLoadError from '~/shared/components/load-error.vue';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Button } from '~/shared/ui/button';

/** Admin home (admin.md Screens, MOD-92, MOD-39): open items per queue, the oldest item's age, my claims. */
const { t } = useI18n();
const { can } = useAdminPermissions();
const age = useQueueAge();

useHead({ title: () => t('admin.queues.dashboard.title') });

const counts = ref<QueueCounts | null>(null);
const loading = ref(true);
const failed = ref(false);

async function load() {
  counts.value = await fetchQueueCounts();
  failed.value = !counts.value;
  loading.value = false;
}
onMounted(load);

const tiles = computed(() => {
  const value = counts.value;
  if (!value) return [];
  return [
    {
      key: 'openReports',
      icon: Flag,
      count: openReportCount(value),
      oldest: value.oldestOpenReportAt,
      to: can(PermissionKey.REPORT_READ) ? ROUTES.admin.reports : null,
      hot: value.autoHidden > 0,
    },
    {
      key: 'autoHidden',
      icon: EyeOff,
      count: value.autoHidden,
      oldest: null,
      to: can(PermissionKey.FLAG_REVIEW)
        ? `${ROUTES.admin.flags}?type=AUTO_HIDDEN`
        : can(PermissionKey.REPORT_READ)
          ? ROUTES.admin.reports
          : null,
      hot: value.autoHidden > 0,
    },
    {
      key: 'pendingAppeals',
      icon: Gavel,
      count: value.pendingAppeals,
      oldest: null,
      to: can(PermissionKey.REPORT_READ) ? ROUTES.admin.appeals : null,
    },
    {
      key: 'openFlags',
      icon: ShieldAlert,
      count: value.openFlags,
      oldest: null,
      to: can(PermissionKey.FLAG_REVIEW) ? ROUTES.admin.flags : null,
      hot: value.openFlags > 0,
    },
    { key: 'myClaims', icon: Hand, count: value.myClaims, oldest: null, to: null },
  ].map((tile) => ({ hot: false, ...tile }));
});
</script>

<template>
  <section class="w-full space-y-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <h1 class="text-2xl font-extrabold">{{ $t('admin.queues.dashboard.title') }}</h1>
      <!-- The one primary action of the console's home (mockup section 06). -->
      <Button v-if="can(PermissionKey.REPORT_READ)" as-child variant="plum" size="sm">
        <NuxtLink :to="ROUTES.admin.reports"><Flag class="size-4" />{{ $t('nav.admin.reports') }}</NuxtLink>
      </Button>
    </div>

    <SharedSpinner v-if="loading" pane />
    <SharedLoadError v-else-if="failed" @retry="load" />

    <div v-else class="grid gap-3.5 sm:grid-cols-2 lg:grid-cols-4">
      <component
        :is="tile.to ? NuxtLink : 'div'"
        v-for="tile in tiles"
        :key="tile.key"
        :to="tile.to ?? undefined"
        class="flex flex-col gap-1 rounded-lg border border-border bg-card p-4 shadow-xs"
        :class="tile.to ? 'transition-[border-color,box-shadow] hover:border-plum-300 hover:shadow-sm' : ''"
      >
        <span class="flex items-center justify-between gap-2">
          <span class="text-xs font-bold text-muted-foreground">{{
            $t(`admin.queues.dashboard.${tile.key}`)
          }}</span>
          <span
            class="flex size-7 items-center justify-center rounded-md"
            :class="
              tile.hot && tile.count
                ? 'bg-destructive/12 text-destructive'
                : 'bg-plum-50 text-accent-foreground'
            "
          >
            <component :is="tile.icon" class="size-4" />
          </span>
        </span>
        <span class="text-26 font-bold leading-tight tracking-tight tabular-nums">{{ tile.count }}</span>
        <span v-if="tile.oldest" class="text-xs font-semibold text-muted-foreground">
          {{ $t('admin.queues.dashboard.oldest', { age: age(tile.oldest) }) }}
        </span>
      </component>
    </div>
  </section>
</template>
