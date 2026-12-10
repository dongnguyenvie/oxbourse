<script setup lang="ts">
import SharedSpinner from '~/shared/components/spinner.vue';
import {
  useLeadPortfolios,
  type CopyLeadPortfolio,
  type PortfolioFilter,
} from '~/features/admin-copy-trading';
import { useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import { onMounted, ref } from 'vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';
import ReasonDialog from './reason-dialog.vue';

type Action = 'suspend' | 'restore' | 'hide' | 'show' | 'cap';

/** The lead portfolios (CPY-50): suspend (copying stops), restore, hide from the leaderboard, edit the staff cap. */
const errorMessage = useAdminErrorMessage();
const { formatDateTime, formatEnum } = useAdminFormat();
const list = useLeadPortfolios();
const { rows, status, loading, busy, failure, pages } = list;

const FILTERS: PortfolioFilter[] = ['', 'active', 'suspended'];

const target = ref<CopyLeadPortfolio | null>(null);
const action = ref<Action>('suspend');
const open = ref(false);

function ask(row: CopyLeadPortfolio, next: Action) {
  target.value = row;
  action.value = next;
  open.value = true;
}

function submit(reason: string, cap: number | null) {
  const id = target.value?.id ?? '';
  switch (action.value) {
    case 'suspend':
      return list.suspend(id, reason);
    case 'restore':
      return list.restore(id, reason);
    case 'hide':
      return list.setHidden(id, true, reason);
    case 'show':
      return list.setHidden(id, false, reason);
    default:
      return list.setCap(id, cap ?? 0, reason);
  }
}

function filter(next: PortfolioFilter) {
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
        >{{
          f ? formatEnum('admin.copyTrading.portfolioStatus', f) : $t('admin.copyTrading.filterAll')
        }}</Button
      >
      <Button variant="outline" size="sm" class="ml-auto" :disabled="busy" @click="list.refresh">{{
        $t('admin.copyTrading.refresh')
      }}</Button>
    </div>
    <p v-if="failure" class="text-sm text-destructive">{{ errorMessage(failure) }}</p>
    <SharedSpinner v-else-if="loading && rows.length === 0" pane />
    <p v-else-if="!loading && rows.length === 0" class="text-sm text-muted-foreground">
      {{ $t('admin.copyTrading.portfolios.empty') }}
    </p>
    <Table v-else :class="busy ? 'opacity-60' : undefined">
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.copyTrading.columns.nickname') }}</TableHead>
          <TableHead>{{ $t('admin.copyTrading.columns.member') }}</TableHead>
          <TableHead>{{ $t('admin.copyTrading.columns.status') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.copyTrading.columns.copiers') }}</TableHead>
          <TableHead>{{ $t('admin.copyTrading.columns.reason') }}</TableHead>
          <TableHead>{{ $t('admin.copyTrading.columns.updated') }}</TableHead>
          <TableHead />
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow v-for="p in rows" :key="p.id">
          <TableCell class="font-medium">{{ p.nickname }}</TableCell>
          <TableCell class="font-mono text-xs">{{ p.memberId }}</TableCell>
          <TableCell class="space-x-1 whitespace-nowrap">
            <Badge variant="soft" :tone="p.status === 'active' ? 'success' : 'danger'">{{
              formatEnum('admin.copyTrading.portfolioStatus', p.status)
            }}</Badge>
            <Badge v-if="p.hidden" variant="soft" tone="muted">{{
              $t('admin.copyTrading.hiddenBadge')
            }}</Badge>
          </TableCell>
          <TableCell class="text-right num">{{ p.maxCopiers }} / {{ p.staffMaxCopiers }}</TableCell>
          <TableCell class="max-w-xs truncate">{{ p.moderationReason ?? '—' }}</TableCell>
          <TableCell class="whitespace-nowrap">{{ formatDateTime(p.updatedAt) }}</TableCell>
          <TableCell class="whitespace-nowrap text-right">
            <Button v-if="p.status === 'active'" size="sm" variant="outline" @click="ask(p, 'suspend')">{{
              $t('admin.copyTrading.suspend')
            }}</Button>
            <Button v-else size="sm" variant="outline" @click="ask(p, 'restore')">{{
              $t('admin.copyTrading.restore')
            }}</Button>
            <Button size="sm" variant="outline" class="ml-2" @click="ask(p, p.hidden ? 'show' : 'hide')">{{
              $t(p.hidden ? 'admin.copyTrading.show' : 'admin.copyTrading.hide')
            }}</Button>
            <Button size="sm" variant="outline" class="ml-2" @click="ask(p, 'cap')">{{
              $t('admin.copyTrading.editCap')
            }}</Button>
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
      :title="$t(`admin.copyTrading.dialog.${action}.title`)"
      :hint="$t(`admin.copyTrading.dialog.${action}.hint`, { nickname: target?.nickname ?? '' })"
      :confirm-label="$t(`admin.copyTrading.dialog.${action}.confirm`)"
      :destructive="action === 'suspend' || action === 'hide'"
      :cap="action === 'cap' ? (target?.staffMaxCopiers ?? 1000) : null"
      :submit="submit"
    />
  </div>
</template>
