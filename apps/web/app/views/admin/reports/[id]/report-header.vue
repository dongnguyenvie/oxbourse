<script setup lang="ts">
import { ChevronDown, ChevronRight } from 'lucide-vue-next';
import { ModerationActionType, ReportStatus, ModerationPriority } from '@repo/core';
import { type AdminReportDetail, useQueueAge } from '~/features/admin-queues';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '~/shared/ui/dropdown-menu';

/** Heading, status and signal badges; Dismiss, Take action and Next (MOD-14). */
defineProps<{
  report: AdminReportDetail;
  targetName: string;
  decidable: boolean;
  actions: ModerationActionType[];
  movingOn: boolean;
}>();
const emit = defineEmits<{ dismiss: []; takeAction: [type: ModerationActionType]; next: [] }>();

const age = useQueueAge();
</script>

<template>
  <header class="flex flex-wrap items-start justify-between gap-4">
    <div class="space-y-2">
      <h1 class="text-2xl font-extrabold">
        {{ $t('admin.queues.report.heading', { name: targetName }) }}
      </h1>
      <div class="flex flex-wrap items-center gap-2">
        <Badge
          variant="soft"
          :tone="
            report.status === ReportStatus.ACTIONED
              ? 'success'
              : report.status === ReportStatus.DISMISSED
                ? 'muted'
                : 'warning'
          "
        >
          {{ $t(`admin.queues.reportStatus.${report.status}`) }}
        </Badge>
        <Badge v-if="report.resolution" variant="soft" tone="muted">{{ report.resolution }}</Badge>
        <Badge v-if="report.targetAutoHidden" variant="soft" tone="danger">{{
          $t('admin.queues.report.autoHidden')
        }}</Badge>
        <Badge v-if="report.priority === ModerationPriority.URGENT" variant="soft" tone="danger">{{
          $t('admin.queues.report.urgent')
        }}</Badge>
        <Badge v-if="report.lowTrust" variant="soft" tone="warning">{{
          $t('admin.queues.report.lowTrust')
        }}</Badge>
        <span class="text-sm text-muted-foreground">{{ age(report.createdAt) }}</span>
      </div>
      <p class="font-mono text-xs text-muted-foreground">{{ report.id }}</p>
    </div>

    <div class="flex flex-wrap gap-2">
      <template v-if="decidable">
        <Button variant="outline" size="sm" @click="emit('dismiss')">{{
          $t('admin.queues.report.dismiss')
        }}</Button>
        <DropdownMenu v-if="actions.length">
          <DropdownMenuTrigger as-child>
            <Button variant="destructive" size="sm">
              {{ $t('admin.queues.report.takeAction') }} <ChevronDown class="ml-1 size-4" />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuItem v-for="type in actions" :key="type" @select="emit('takeAction', type)">
              {{ $t(`admin.actions.${type.toLowerCase()}.button`) }}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </template>
      <Button variant="ghost" size="sm" :disabled="movingOn" @click="emit('next')">
        {{ $t('admin.queues.report.next') }} <ChevronRight class="ml-1 size-4" />
      </Button>
    </div>
  </header>
</template>
