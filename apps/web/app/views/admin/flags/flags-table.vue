<script setup lang="ts">
import { ROUTES } from '~/core/navigation/routes';
import { ModerationPriority } from '@repo/core';
import { useQueueAge, type FlagQueueRow, type useFlagQueue } from '~/features/admin-queues';
import { NuxtLink } from '#components';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';

defineProps<{
  rows: FlagQueueRow[];
  busy: boolean;
  canReview: boolean;
  pages: ReturnType<typeof useFlagQueue>['pages'];
}>();
const emit = defineEmits<{ dismiss: [flag: FlagQueueRow]; page: [page: number] }>();

const age = useQueueAge();

/** `details` is free-form JSON from the safety service; shown as `key: value`. */
function detailText(details: unknown): string {
  if (!details || typeof details !== 'object') return '';
  return Object.entries(details as Record<string, unknown>)
    .map(([key, value]) => `${key}: ${typeof value === 'object' ? JSON.stringify(value) : String(value)}`)
    .join(' · ');
}
</script>

<template>
  <Card class="py-0" :class="busy ? 'opacity-60' : ''">
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.queues.flags.columns.member') }}</TableHead>
          <TableHead>{{ $t('admin.queues.flags.columns.type') }}</TableHead>
          <TableHead>{{ $t('admin.queues.flags.columns.details') }}</TableHead>
          <TableHead>{{ $t('admin.queues.flags.columns.age') }}</TableHead>
          <TableHead class="text-right" />
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow v-for="flag in rows" :key="flag.id">
          <TableCell>
            <NuxtLink :to="ROUTES.admin.userDetail(flag.userId)" class="font-medium hover:underline">
              {{ flag.userName ?? $t('admin.detail.noName') }}
            </NuxtLink>
            <span v-if="flag.userStatus" class="ml-2 text-xs text-muted-foreground">{{
              $t(`admin.memberStatus.${flag.userStatus}`)
            }}</span>
          </TableCell>
          <TableCell>
            <div class="flex flex-wrap gap-1">
              <Badge variant="outline">{{ $t(`admin.queues.flagTypes.${flag.type}`) }}</Badge>
              <Badge v-if="flag.priority === ModerationPriority.URGENT" variant="soft" tone="danger">{{
                $t('admin.queues.report.urgent')
              }}</Badge>
            </div>
          </TableCell>
          <TableCell
            class="max-w-sm truncate font-mono text-xs text-muted-foreground"
            :title="detailText(flag.details)"
          >
            {{ detailText(flag.details) }}
          </TableCell>
          <TableCell class="whitespace-nowrap">{{ age(flag.createdAt) }}</TableCell>
          <TableCell class="text-right">
            <Button v-if="canReview" size="sm" variant="outline" @click="emit('dismiss', flag)">
              {{ $t('admin.queues.flags.dismiss') }}
            </Button>
          </TableCell>
        </TableRow>
      </TableBody>
    </Table>
    <div class="border-t px-4 py-2">
      <SharedPaginationControls
        :page="pages.page.value"
        :page-count="pages.pageCount.value"
        :disabled="busy"
        :next-disabled="!pages.hasNext.value || busy"
        @update:page="emit('page', $event)"
      />
    </div>
  </Card>
</template>
