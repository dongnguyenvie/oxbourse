<script setup lang="ts">
import { formatUnits } from '~/features/admin-assets';
import { useAdminErrorMessage, useAdminFormat, useAdminSessionStore } from '~/features/admin';
import {
  WITHDRAWAL_STATUSES,
  useWithdrawalsQueue,
  type AdminWithdrawalRow,
  type AdminWithdrawalStatus,
} from '~/features/admin-wallet';
import type { ApiFailure } from '~/core/api/api-errors';
import { computed, onMounted, ref, watch } from 'vue';
import { useHead, useI18n } from '#imports';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '~/shared/ui/dialog';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import { Textarea } from '~/shared/ui/textarea';

/**
 * Withdrawals queue (XAD-30, WAL-21). A request at or above the review threshold waits in
 * `REQUESTED`; staff approve or reject it with a reason shown to the member. At or above the dual
 * threshold the first approval is recorded and a second, different staff member approves
 * (four-eyes): the first approver sees "awaiting second approver" instead of the buttons; the API
 * refuses the same approver again anyway. A stuck withdrawal is replaced with a higher fee while
 * `SIGNING` or `BROADCAST`, or failed with a reason (also while `APPROVED`); the API refuses either
 * when the transaction may already be mined (WAL-25). Every action asks for confirmation. Amounts
 * are integer base units shown at the asset scale.
 */
const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const { formatDateTime, formatEnum } = useAdminFormat();
const session = useAdminSessionStore();
const queue = useWithdrawalsQueue();
const { status, rows, loading, busy, failure, pages } = queue;

useHead({ title: () => t('admin.withdrawals.title') });

const ALL = 'all';
const statusFilter = computed({
  get: () => status.value ?? ALL,
  set: (value: string) => (status.value = value === ALL ? null : (value as AdminWithdrawalStatus)),
});
watch(status, () => void queue.refresh());
onMounted(queue.refresh);

const amount = (row: AdminWithdrawalRow) => `${formatUnits(row.amount, row.scale)} ${row.asset}`;
const shortAddress = (a: string) => (a.length > 16 ? `${a.slice(0, 8)}…${a.slice(-6)}` : a);
const firstApprovedByMe = (row: AdminWithdrawalRow) =>
  row.dualRequired && !!row.firstApproverId && row.firstApproverId === session.admin?.id;
const approvals = (row: AdminWithdrawalRow) => `${row.firstApproverId ? 1 : 0}/${row.dualRequired ? 2 : 1}`;

const canReplace = (row: AdminWithdrawalRow) => row.status === 'SIGNING' || row.status === 'BROADCAST';
const canFail = (row: AdminWithdrawalRow) => row.status === 'APPROVED' || canReplace(row);

type Action = 'approve' | 'reject' | 'replace' | 'fail';
const needsReason = (action: Action) => action === 'reject' || action === 'fail';
const destructive = (action: Action) => needsReason(action);

const deciding = ref<{ row: AdminWithdrawalRow; action: Action } | null>(null);
const reason = ref('');
const decisionBusy = ref(false);
const decisionFailure = ref<ApiFailure | null>(null);
const decisionOpen = computed({
  get: () => deciding.value !== null,
  set: (value: boolean) => {
    if (!value) deciding.value = null;
  },
});
function startDecision(row: AdminWithdrawalRow, action: Action) {
  reason.value = '';
  decisionFailure.value = null;
  deciding.value = { row, action };
}
const canConfirm = computed(
  () => !!deciding.value && (!needsReason(deciding.value.action) || reason.value.trim().length > 0),
);
async function confirmDecision() {
  if (!deciding.value || !canConfirm.value) return;
  const { row, action } = deciding.value;
  const run: Record<Action, () => Promise<ApiFailure | null>> = {
    approve: () => queue.approve(row.id),
    reject: () => queue.reject(row.id, reason.value),
    replace: () => queue.replace(row.id),
    fail: () => queue.fail(row.id, reason.value),
  };
  decisionBusy.value = true;
  decisionFailure.value = await run[action]();
  decisionBusy.value = false;
  if (!decisionFailure.value) deciding.value = null;
}
</script>

<template>
  <section class="w-full space-y-4">
    <h1 class="text-2xl font-extrabold">{{ $t('admin.withdrawals.title') }}</h1>

    <div class="flex flex-wrap items-end gap-3">
      <div class="grid gap-1">
        <Label class="text-xs text-muted-foreground">{{ $t('admin.withdrawals.columns.status') }}</Label>
        <Select v-model="statusFilter">
          <SelectTrigger class="w-44" :aria-label="$t('admin.withdrawals.columns.status')"
            ><SelectValue
          /></SelectTrigger>
          <SelectContent>
            <SelectItem :value="ALL">{{ $t('admin.withdrawals.allStatuses') }}</SelectItem>
            <SelectItem v-for="s in WITHDRAWAL_STATUSES" :key="s" :value="s">{{
              formatEnum('admin.withdrawals.enums.status', s)
            }}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <p class="text-sm text-muted-foreground">{{ $t('admin.withdrawals.hint') }}</p>
    </div>

    <p v-if="failure" class="text-sm text-destructive">{{ errorMessage(failure) }}</p>
    <p v-else-if="!loading && rows.length === 0" class="text-sm text-muted-foreground">
      {{ $t('admin.withdrawals.empty') }}
    </p>
    <Table v-else :class="busy ? 'opacity-60' : undefined">
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.withdrawals.columns.requested') }}</TableHead>
          <TableHead>{{ $t('admin.withdrawals.columns.member') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.withdrawals.columns.amount') }}</TableHead>
          <TableHead>{{ $t('admin.withdrawals.columns.to') }}</TableHead>
          <TableHead>{{ $t('admin.withdrawals.columns.risk') }}</TableHead>
          <TableHead>{{ $t('admin.withdrawals.columns.approvals') }}</TableHead>
          <TableHead>{{ $t('admin.withdrawals.columns.status') }}</TableHead>
          <TableHead />
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow v-for="w in rows" :key="w.id">
          <TableCell class="whitespace-nowrap">{{ formatDateTime(w.createdAt) }}</TableCell>
          <TableCell class="font-mono text-xs">{{ w.userId }}</TableCell>
          <TableCell class="text-right font-mono tabular-nums">{{ amount(w) }}</TableCell>
          <TableCell class="font-mono text-xs" :title="w.address">{{ shortAddress(w.address) }}</TableCell>
          <TableCell>
            <span v-if="!w.riskFlags.length" class="text-muted-foreground">—</span>
            <Badge v-for="f in w.riskFlags" :key="f" variant="soft" tone="warning" class="mr-1">{{
              formatEnum('admin.withdrawals.enums.risk', f)
            }}</Badge>
          </TableCell>
          <TableCell class="font-mono tabular-nums">{{ approvals(w) }}</TableCell>
          <TableCell>
            {{ formatEnum('admin.withdrawals.enums.status', w.status) }}
            <div
              v-if="w.rejectReason"
              class="max-w-48 truncate text-xs text-muted-foreground"
              :title="w.rejectReason"
            >
              {{ w.rejectReason }}
            </div>
            <div
              v-if="w.failureReason"
              class="max-w-48 truncate text-xs text-muted-foreground"
              :title="w.failureReason"
            >
              {{ w.failureReason }}
            </div>
          </TableCell>
          <TableCell class="whitespace-nowrap text-right">
            <template v-if="w.status === 'REQUESTED'">
              <span v-if="firstApprovedByMe(w)" class="text-xs text-muted-foreground">{{
                $t('admin.withdrawals.awaitingSecond')
              }}</span>
              <template v-else>
                <Button size="sm" variant="outline" class="mr-2" @click="startDecision(w, 'reject')">{{
                  $t('admin.withdrawals.reject')
                }}</Button>
                <Button size="sm" @click="startDecision(w, 'approve')">{{
                  $t('admin.withdrawals.approve')
                }}</Button>
              </template>
            </template>
            <Button
              v-if="canReplace(w)"
              size="sm"
              variant="outline"
              class="mr-2"
              @click="startDecision(w, 'replace')"
              >{{ $t('admin.withdrawals.replace') }}</Button
            >
            <Button v-if="canFail(w)" size="sm" variant="destructive" @click="startDecision(w, 'fail')">{{
              $t('admin.withdrawals.fail')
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
      @update:page="queue.goTo"
    />

    <Dialog v-model:open="decisionOpen">
      <DialogContent class="max-w-md">
        <DialogHeader v-if="deciding">
          <DialogTitle>{{ $t(`admin.withdrawals.${deciding.action}Title`) }}</DialogTitle>
          <DialogDescription>
            <span class="font-mono tabular-nums">{{ amount(deciding.row) }}</span>
            · <span class="font-mono text-xs">{{ shortAddress(deciding.row.address) }}</span>
            <template v-if="deciding.action === 'approve' && deciding.row.dualRequired">
              · {{ $t('admin.withdrawals.dualHint') }}</template
            >
            <span v-if="deciding.action === 'replace'" class="mt-2 block">{{
              $t('admin.withdrawals.replaceHint')
            }}</span>
            <span v-else-if="deciding.action === 'fail'" class="mt-2 block">{{
              $t('admin.withdrawals.failHint')
            }}</span>
          </DialogDescription>
        </DialogHeader>
        <div v-if="deciding && needsReason(deciding.action)" class="grid gap-1">
          <Label for="withdrawal-reason" class="text-xs text-muted-foreground">{{
            $t('admin.withdrawals.reason')
          }}</Label>
          <Textarea id="withdrawal-reason" v-model="reason" maxlength="500" rows="3" />
        </div>
        <p v-if="decisionFailure" class="text-sm text-destructive">{{ errorMessage(decisionFailure) }}</p>
        <DialogFooter class="gap-2">
          <Button variant="outline" :disabled="decisionBusy" @click="decisionOpen = false">{{
            $t('admin.actions.cancel')
          }}</Button>
          <Button
            v-if="deciding"
            :variant="destructive(deciding.action) ? 'destructive' : 'default'"
            :disabled="decisionBusy || !canConfirm"
            @click="confirmDecision"
            >{{ $t(`admin.withdrawals.${deciding.action}`) }}</Button
          >
        </DialogFooter>
      </DialogContent>
    </Dialog>
  </section>
</template>
