<script setup lang="ts">
import SharedSpinner from '~/shared/components/spinner.vue';
import { PermissionKey } from '@repo/core';
import {
  ADJUSTMENT_STATUSES,
  groupDigits,
  useLedgerAdjustments,
  type AdminLedgerAdjustment,
  type AdminLedgerAdjustmentStatus,
} from '~/features/admin-ledger';
import {
  useAdminErrorMessage,
  useAdminFormat,
  useAdminPermissions,
  useAdminSessionStore,
} from '~/features/admin';
import type { ApiFailure } from '~/core/api/api-errors';
import { computed, onMounted, ref, watch } from 'vue';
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
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';
import RequestDialog from './request-dialog.vue';

/**
 * Four-eyes adjustments (XAD-31): a staff member requests, a second one approves (posts one
 * balanced `adjustment` entry) or rejects. The requester sees no decision buttons on their own
 * request; the API refuses it anyway (`FOUR_EYES_REQUIRED`).
 */
const errorMessage = useAdminErrorMessage();
const { formatDateTime, formatEnum } = useAdminFormat();
const { can } = useAdminPermissions();
const session = useAdminSessionStore();
const adjustments = useLedgerAdjustments();
const { status, rows, loading, busy, failure, pages } = adjustments;

const canAdjust = computed(() => can(PermissionKey.EXCHANGE_LEDGER_ADJUST));
const ALL = 'all';
const statusFilter = computed({
  get: () => status.value ?? ALL,
  set: (value: string) => (status.value = value === ALL ? null : (value as AdminLedgerAdjustmentStatus)),
});
watch(status, () => void adjustments.refresh());
onMounted(adjustments.refresh);

const requestOpen = ref(false);

const deciding = ref<{ row: AdminLedgerAdjustment; approve: boolean } | null>(null);
const note = ref('');
const decisionBusy = ref(false);
const decisionFailure = ref<ApiFailure | null>(null);
const decisionOpen = computed({
  get: () => deciding.value !== null,
  set: (value: boolean) => {
    if (!value) deciding.value = null;
  },
});
function startDecision(row: AdminLedgerAdjustment, approve: boolean) {
  note.value = '';
  decisionFailure.value = null;
  deciding.value = { row, approve };
}
async function confirmDecision() {
  if (!deciding.value) return;
  decisionBusy.value = true;
  decisionFailure.value = await adjustments.decide(deciding.value.row.id, deciding.value.approve, note.value);
  decisionBusy.value = false;
  if (!decisionFailure.value) deciding.value = null;
}

const mine = (row: AdminLedgerAdjustment) => row.requestedBy === session.admin?.id;
</script>

<template>
  <div class="space-y-4">
    <div class="flex flex-wrap items-end gap-3">
      <div class="grid gap-1">
        <Label class="text-xs text-muted-foreground">{{ $t('admin.ledger.columns.status') }}</Label>
        <Select v-model="statusFilter">
          <SelectTrigger class="w-40" :aria-label="$t('admin.ledger.columns.status')"
            ><SelectValue
          /></SelectTrigger>
          <SelectContent>
            <SelectItem :value="ALL">{{ $t('admin.ledger.adjustments.allStatuses') }}</SelectItem>
            <SelectItem v-for="s in ADJUSTMENT_STATUSES" :key="s" :value="s">{{
              formatEnum('admin.ledger.enums.adjustmentStatus', s)
            }}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <p class="text-sm text-muted-foreground">{{ $t('admin.ledger.adjustments.hint') }}</p>
      <Button v-if="canAdjust" class="ml-auto" @click="requestOpen = true">{{
        $t('admin.ledger.adjustments.new')
      }}</Button>
    </div>

    <p v-if="failure" class="text-sm text-destructive">{{ errorMessage(failure) }}</p>
    <SharedSpinner v-else-if="loading && rows.length === 0" pane />
    <p v-else-if="!loading && rows.length === 0" class="text-sm text-muted-foreground">
      {{ $t('admin.ledger.adjustments.empty') }}
    </p>
    <Table v-else :class="busy ? 'opacity-60' : undefined">
      <TableHeader>
        <TableRow>
          <TableHead>{{ $t('admin.ledger.columns.date') }}</TableHead>
          <TableHead>{{ $t('admin.ledger.columns.member') }}</TableHead>
          <TableHead>{{ $t('admin.ledger.columns.asset') }}</TableHead>
          <TableHead>{{ $t('admin.ledger.columns.side') }}</TableHead>
          <TableHead class="text-right">{{ $t('admin.ledger.columns.amount') }}</TableHead>
          <TableHead>{{ $t('admin.ledger.columns.reason') }}</TableHead>
          <TableHead>{{ $t('admin.ledger.columns.status') }}</TableHead>
          <TableHead />
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow v-for="a in rows" :key="a.id">
          <TableCell class="whitespace-nowrap">{{ formatDateTime(a.createdAt) }}</TableCell>
          <TableCell class="font-mono text-xs">{{ a.memberId }}</TableCell>
          <TableCell class="font-mono text-xs"
            >{{ a.assetId }} · {{ formatEnum('admin.ledger.enums.book', a.book) }} ·
            {{ formatEnum('admin.ledger.enums.wallet', a.walletType) }}</TableCell
          >
          <TableCell>{{ formatEnum('admin.ledger.enums.adjustmentSide', a.side) }}</TableCell>
          <TableCell class="text-right num">{{ groupDigits(a.amount) }}</TableCell>
          <TableCell class="max-w-64 truncate" :title="a.reason">{{ a.reason }}</TableCell>
          <TableCell>{{ formatEnum('admin.ledger.enums.adjustmentStatus', a.status) }}</TableCell>
          <TableCell class="whitespace-nowrap text-right">
            <template v-if="a.status === 'pending' && canAdjust">
              <span v-if="mine(a)" class="text-xs text-muted-foreground">{{
                $t('admin.ledger.adjustments.awaitingSecond')
              }}</span>
              <template v-else>
                <Button size="sm" variant="outline" class="mr-2" @click="startDecision(a, false)">{{
                  $t('admin.ledger.adjustments.reject')
                }}</Button>
                <Button size="sm" @click="startDecision(a, true)">{{
                  $t('admin.ledger.adjustments.approve')
                }}</Button>
              </template>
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
      @update:page="adjustments.goTo"
    />

    <RequestDialog v-model:open="requestOpen" :submit="adjustments.request" />

    <Dialog v-model:open="decisionOpen">
      <DialogContent class="max-w-md">
        <DialogHeader v-if="deciding">
          <DialogTitle>{{
            deciding.approve
              ? $t('admin.ledger.adjustments.approveTitle')
              : $t('admin.ledger.adjustments.rejectTitle')
          }}</DialogTitle>
          <DialogDescription>
            {{ formatEnum('admin.ledger.enums.adjustmentSide', deciding.row.side) }}
            <span class="num">{{ groupDigits(deciding.row.amount) }}</span>
            · {{ deciding.row.reason }}
          </DialogDescription>
        </DialogHeader>
        <div class="grid gap-1">
          <Label for="adjustment-note" class="text-xs text-muted-foreground">{{
            $t('admin.ledger.adjustments.note')
          }}</Label>
          <Textarea id="adjustment-note" v-model="note" maxlength="500" rows="3" />
        </div>
        <p v-if="decisionFailure" class="text-sm text-destructive">{{ errorMessage(decisionFailure) }}</p>
        <DialogFooter class="gap-2">
          <Button variant="outline" :disabled="decisionBusy" @click="decisionOpen = false">{{
            $t('admin.actions.cancel')
          }}</Button>
          <Button
            :variant="deciding?.approve ? 'default' : 'destructive'"
            :disabled="decisionBusy"
            @click="confirmDecision"
            >{{
              deciding?.approve
                ? $t('admin.ledger.adjustments.approve')
                : $t('admin.ledger.adjustments.reject')
            }}</Button
          >
        </DialogFooter>
      </DialogContent>
    </Dialog>
  </div>
</template>
