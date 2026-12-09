<script setup lang="ts">
import { Trash2 } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import type { BanEntryRow } from '~/features/admin-ban-list';
import { useAdminFormat } from '~/features/admin';
import type { Ref } from 'vue';
import { NuxtLink } from '#components';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';

defineProps<{
  rows: BanEntryRow[];
  busy: boolean;
  canWrite: boolean;
  pages: { page: Ref<number>; pageCount: Ref<number>; hasNext: Ref<boolean> };
}>();
const emit = defineEmits<{ remove: [row: BanEntryRow]; page: [page: number] }>();
const { formatDateTime, formatEnum } = useAdminFormat();
</script>

<template>
  <Card class="py-0">
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.banList.columns.kind') }}</TableHead>
          <TableHead>{{ $t('admin.banList.columns.hash') }}</TableHead>
          <TableHead>{{ $t('admin.banList.columns.reason') }}</TableHead>
          <TableHead>{{ $t('admin.banList.columns.member') }}</TableHead>
          <TableHead>{{ $t('admin.banList.columns.createdBy') }}</TableHead>
          <TableHead>{{ $t('admin.banList.columns.createdAt') }}</TableHead>
          <TableHead v-if="canWrite" class="w-12"
            ><span class="sr-only">{{ $t('admin.banList.remove') }}</span></TableHead
          >
        </TableRow>
      </TableHeader>
      <TableBody :class="{ 'opacity-60': busy }">
        <TableRow v-for="row in rows" :key="row.id">
          <TableCell>{{ formatEnum('admin.banList.kinds', row.kind) }}</TableCell>
          <TableCell class="font-mono text-muted-foreground">{{ row.hashPrefix }}…</TableCell>
          <TableCell>{{ formatEnum('admin.reasons', row.reason) }}</TableCell>
          <TableCell>
            <NuxtLink
              v-if="row.userId"
              :to="ROUTES.admin.userDetail(row.userId)"
              class="font-mono text-xs underline underline-offset-2"
            >
              {{ row.userId }}
            </NuxtLink>
            <span v-else class="text-muted-foreground">{{ $t('admin.banList.manual') }}</span>
          </TableCell>
          <TableCell>{{ row.actorEmail ?? row.actorId ?? $t('admin.audit.system') }}</TableCell>
          <TableCell class="whitespace-nowrap">{{ formatDateTime(row.createdAt) }}</TableCell>
          <TableCell v-if="canWrite">
            <Button
              variant="ghost"
              size="icon"
              :aria-label="$t('admin.banList.remove')"
              @click="emit('remove', row)"
            >
              <Trash2 class="size-4" />
            </Button>
          </TableCell>
        </TableRow>
      </TableBody>
    </Table>
    <div class="border-t p-3">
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
