<script setup lang="ts">
import SharedSpinner from '~/shared/components/spinner.vue';
import {
  useLeadApplications,
  type ApplicationFilter,
  type CopyLeadApplication,
} from '~/features/admin-copy-trading';
import { useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import { onMounted, ref } from 'vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';
import ReasonDialog from './reason-dialog.vue';

/** The lead trader applications (CPY-50): approve creates the portfolio, reject sends the reason to the applicant. */
const errorMessage = useAdminErrorMessage();
const { formatDateTime, formatEnum } = useAdminFormat();
const list = useLeadApplications();
const { rows, status, loading, busy, failure, pages } = list;

const FILTERS: ApplicationFilter[] = ['pending', 'approved', 'rejected', ''];
const tone = (s: string): 'success' | 'warning' | 'danger' =>
  s === 'approved' ? 'success' : s === 'rejected' ? 'danger' : 'warning';

const target = ref<CopyLeadApplication | null>(null);
const mode = ref<'approve' | 'reject'>('approve');
const open = ref(false);

function ask(row: CopyLeadApplication, next: 'approve' | 'reject') {
  target.value = row;
  mode.value = next;
  open.value = true;
}

function submit(reason: string) {
  const id = target.value?.id ?? '';
  return mode.value === 'approve' ? list.approve(id, reason) : list.reject(id, reason);
}

function filter(next: ApplicationFilter) {
  status.value = next;
  return list.refresh();
}

onMounted(list.refresh);
</script>

<template>
  <div class="space-y-4">
    <div class="flex flex-wrap items-center gap-2">
      <Button
        v-for="f in FILTERS"
        :key="f || 'all'"
        size="sm"
        :variant="status === f ? 'default' : 'outline'"
        :disabled="busy"
        @click="filter(f)"
        >{{ f ? formatEnum('admin.copyTrading.status', f) : $t('admin.copyTrading.filterAll') }}</Button
      >
      <Button variant="outline" size="sm" class="ml-auto" :disabled="busy" @click="list.refresh">{{
        $t('admin.copyTrading.refresh')
      }}</Button>
    </div>
    <p v-if="failure" class="text-sm text-destructive">{{ errorMessage(failure) }}</p>
    <SharedSpinner v-else-if="loading && rows.length === 0" pane />
    <p v-else-if="!loading && rows.length === 0" class="text-sm text-muted-foreground">
      {{ $t('admin.copyTrading.applications.empty') }}
    </p>
    <Table v-else :class="busy ? 'opacity-60' : undefined">
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.copyTrading.columns.nickname') }}</TableHead>
          <TableHead>{{ $t('admin.copyTrading.columns.member') }}</TableHead>
          <TableHead>{{ $t('admin.copyTrading.columns.bio') }}</TableHead>
          <TableHead>{{ $t('admin.copyTrading.columns.status') }}</TableHead>
          <TableHead>{{ $t('admin.copyTrading.columns.reason') }}</TableHead>
          <TableHead>{{ $t('admin.copyTrading.columns.created') }}</TableHead>
          <TableHead />
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow v-for="a in rows" :key="a.id">
          <TableCell class="font-medium">{{ a.nickname }}</TableCell>
          <TableCell class="font-mono text-xs">{{ a.memberId }}</TableCell>
          <TableCell class="max-w-xs truncate">{{ a.bio || '—' }}</TableCell>
          <TableCell>
            <Badge variant="soft" :tone="tone(a.status)">{{
              formatEnum('admin.copyTrading.status', a.status)
            }}</Badge>
          </TableCell>
          <TableCell class="max-w-xs truncate">{{ a.reason ?? '—' }}</TableCell>
          <TableCell class="whitespace-nowrap">{{ formatDateTime(a.createdAt) }}</TableCell>
          <TableCell class="whitespace-nowrap text-right">
            <template v-if="a.status === 'pending'">
              <Button size="sm" variant="outline" @click="ask(a, 'approve')">{{
                $t('admin.copyTrading.approve')
              }}</Button>
              <Button size="sm" variant="outline" class="ml-2" @click="ask(a, 'reject')">{{
                $t('admin.copyTrading.reject')
              }}</Button>
            </template>
          </TableCell>
        </TableRow>
      </TableBody>
    </Table>
    <SharedPaginationControls
      :page="pages.page.value"
      :page-count="pages.pageCount.value"
      :disabled="busy"
      :next-disabled="!pages.hasNext.value || busy"
      @update:page="list.goTo"
    />
    <ReasonDialog
      v-model:open="open"
      :title="$t(mode === 'approve' ? 'admin.copyTrading.approveTitle' : 'admin.copyTrading.rejectTitle')"
      :hint="
        $t(mode === 'approve' ? 'admin.copyTrading.approveHint' : 'admin.copyTrading.rejectHint', {
          nickname: target?.nickname ?? '',
        })
      "
      :confirm-label="$t(mode === 'approve' ? 'admin.copyTrading.approve' : 'admin.copyTrading.reject')"
      :destructive="mode === 'reject'"
      :reason-optional="mode === 'approve'"
      :submit="submit"
    />
  </div>
</template>
