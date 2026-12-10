<script setup lang="ts">
import { PermissionKey } from '@repo/core';
import { CandlestickChart } from 'lucide-vue-next';
import { useAdminErrorMessage, useAdminFormat, useAdminPermissions } from '~/features/admin';
import {
  AdminBinarySymbolDialog,
  ROUND_STATUSES,
  formatDecimal,
  formatMinor,
  useBinaryAdmin,
  type BinarySymbolRow,
} from '~/features/admin-binary';
import { computed, onMounted, ref, watch } from 'vue';
import { useHead, useI18n } from '#imports';
import SharedPaginationControls from '~/shared/components/pagination-controls.vue';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Alert, AlertDescription } from '~/shared/ui/alert';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '~/shared/ui/tabs';

/** Binary symbols, the round browser and the pool P&L (XAD-20, XAD-23..25). */
const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const { formatDateTime } = useAdminFormat();
const { can } = useAdminPermissions();
const admin = useBinaryAdmin();
const {
  symbolsFailure,
  roundsFailure,
  poolFailure,
  saveFailure,
  symbols,
  symbolsLoading,
  saving,
  roundFilters,
  rounds,
  roundsLoading,
  roundsBusy,
  roundPages,
  poolFilters,
  pool,
  poolLoading,
} = admin;

useHead({ title: () => t('admin.binary.title') });

const canWrite = computed(() => can(PermissionKey.EXCHANGE_BINARY_WRITE));
const ALL = 'all';
const POOL_DAYS = [1, 7, 30, 90];

const symbolFilter = computed({
  get: () => roundFilters.symbol ?? ALL,
  set: (value: string) => (roundFilters.symbol = value === ALL ? null : value),
});
const statusFilter = computed({
  get: () => roundFilters.status ?? ALL,
  set: (value: string) => (roundFilters.status = value === ALL ? null : value),
});
const book = computed({
  get: () => poolFilters.book,
  set: (value: string) => (poolFilters.book = value === 'paper' ? 'paper' : 'real'),
});
const days = computed({
  get: () => String(poolFilters.days),
  set: (value: string) => (poolFilters.days = Number(value)),
});

watch(
  () => [roundFilters.symbol, roundFilters.status],
  () => void admin.searchRounds(),
);
watch(
  () => [poolFilters.book, poolFilters.days],
  () => void admin.loadPool(),
);
onMounted(() => {
  void admin.loadSymbols();
  void admin.searchRounds();
  void admin.loadPool();
});

const loadFailures = computed(() =>
  [symbolsFailure.value, roundsFailure.value, poolFailure.value].filter((f) => f !== null),
);

const editingId = ref<string | null>(null);
function edit(id: string) {
  saveFailure.value = null;
  editingId.value = id;
}
const editing = computed<BinarySymbolRow | null>(
  () => symbols.value.find((row) => row.id === editingId.value) ?? null,
);
const dialogOpen = computed({
  get: () => editing.value !== null,
  set: (value: boolean) => {
    if (!value) editingId.value = null;
  },
});

/** A P&L sign is shown with `+` / `−` so the colour is never the only cue. */
const signed = (minor: string) => (/^[1-9]/.test(minor) ? `+${formatMinor(minor)}` : formatMinor(minor));
const pnlClass = (minor: string) =>
  minor.startsWith('-') ? 'text-destructive' : /^[1-9]/.test(minor) ? 'text-success' : '';
const statusTone = (status: string) =>
  status === 'open' ? 'accent' : status === 'settled' ? 'success' : status === 'void' ? 'danger' : 'muted';
</script>

<template>
  <section class="w-full space-y-4">
    <h1 class="text-2xl font-extrabold">{{ $t('admin.binary.title') }}</h1>

    <Alert v-for="(failed, index) in loadFailures" :key="index" variant="destructive">
      <AlertDescription>{{ errorMessage(failed) }}</AlertDescription>
    </Alert>

    <Tabs default-value="symbols">
      <TabsList>
        <TabsTrigger value="symbols">{{ $t('admin.binary.tabs.symbols') }}</TabsTrigger>
        <TabsTrigger value="rounds">{{ $t('admin.binary.tabs.rounds') }}</TabsTrigger>
        <TabsTrigger value="pool">{{ $t('admin.binary.tabs.pool') }}</TabsTrigger>
      </TabsList>

      <TabsContent value="symbols">
        <Card class="py-0">
          <SharedSpinner v-if="symbolsLoading" pane />
          <div
            v-else-if="!symbols.length"
            class="flex flex-col items-center gap-2 py-16 text-muted-foreground"
          >
            <CandlestickChart class="size-8" />
            {{ $t('admin.binary.empty') }}
          </div>
          <Table v-else>
            <TableHeader>
              <TableRow>
                <TableHead>{{ $t('admin.binary.fields.code') }}</TableHead>
                <TableHead>{{ $t('admin.binary.fields.index') }}</TableHead>
                <TableHead>{{ $t('admin.binary.fields.length') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.binary.fields.payoutRate') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.binary.fields.minStake') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.binary.fields.maxStake') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.binary.fields.maxExposure') }}</TableHead>
                <TableHead>{{ $t('admin.binary.fields.enabled') }}</TableHead>
                <TableHead v-if="canWrite" class="text-right">{{
                  $t('admin.binary.fields.actions')
                }}</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              <TableRow v-for="row in symbols" :key="row.id">
                <TableCell class="font-mono font-semibold">{{ row.code }}</TableCell>
                <TableCell class="font-mono">{{ row.indexSymbol }}</TableCell>
                <TableCell>{{ $t('admin.binary.seconds', { count: row.roundSeconds }) }}</TableCell>
                <TableCell class="text-right font-mono">{{ formatDecimal(row.payoutRate) }}</TableCell>
                <TableCell class="text-right font-mono">{{ formatMinor(row.minStake) }}</TableCell>
                <TableCell class="text-right font-mono">{{ formatMinor(row.maxStake) }}</TableCell>
                <TableCell class="text-right font-mono">{{ formatMinor(row.maxExposure) }}</TableCell>
                <TableCell>
                  <Badge variant="soft" :tone="row.enabled ? 'success' : 'muted'">{{
                    row.enabled ? $t('admin.binary.enabled') : $t('admin.binary.disabled')
                  }}</Badge>
                </TableCell>
                <TableCell v-if="canWrite" class="text-right">
                  <Button size="sm" variant="outline" @click="edit(row.id)">{{
                    $t('admin.binary.edit')
                  }}</Button>
                </TableCell>
              </TableRow>
            </TableBody>
          </Table>
        </Card>
      </TabsContent>

      <TabsContent value="rounds" class="space-y-3">
        <div class="flex flex-wrap items-center gap-3">
          <Select v-model="symbolFilter">
            <SelectTrigger class="w-44" :aria-label="$t('admin.binary.fields.code')"
              ><SelectValue
            /></SelectTrigger>
            <SelectContent>
              <SelectItem :value="ALL">{{ $t('admin.binary.allSymbols') }}</SelectItem>
              <SelectItem v-for="row in symbols" :key="row.id" :value="row.code">{{ row.code }}</SelectItem>
            </SelectContent>
          </Select>
          <Select v-model="statusFilter">
            <SelectTrigger class="w-44" :aria-label="$t('admin.binary.rounds.status')"
              ><SelectValue
            /></SelectTrigger>
            <SelectContent>
              <SelectItem :value="ALL">{{ $t('admin.binary.allStatuses') }}</SelectItem>
              <SelectItem v-for="value in ROUND_STATUSES" :key="value" :value="value">{{
                $t(`admin.binary.status.${value}`)
              }}</SelectItem>
            </SelectContent>
          </Select>
        </div>
        <Card class="py-0">
          <SharedSpinner v-if="roundsLoading" pane />
          <div
            v-else-if="!rounds.length"
            class="flex flex-col items-center gap-2 py-16 text-muted-foreground"
          >
            <CandlestickChart class="size-8" />
            {{ $t('admin.binary.empty') }}
          </div>
          <Table v-else :class="{ 'opacity-60': roundsBusy }">
            <TableHeader>
              <TableRow>
                <TableHead>{{ $t('admin.binary.fields.code') }}</TableHead>
                <TableHead>{{ $t('admin.binary.rounds.opens') }}</TableHead>
                <TableHead>{{ $t('admin.binary.rounds.status') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.binary.rounds.openPrice') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.binary.rounds.closePrice') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.binary.rounds.up') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.binary.rounds.down') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.binary.fields.payoutRate') }}</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              <TableRow v-for="row in rounds" :key="row.id">
                <TableCell class="font-mono font-semibold">{{ row.symbol }}</TableCell>
                <TableCell class="whitespace-nowrap">{{ formatDateTime(row.opensAt) }}</TableCell>
                <TableCell>
                  <Badge variant="soft" :tone="statusTone(row.status)">{{
                    $t(`admin.binary.status.${row.status}`)
                  }}</Badge>
                </TableCell>
                <TableCell class="text-right font-mono">{{
                  row.openPrice ? formatDecimal(row.openPrice) : '—'
                }}</TableCell>
                <TableCell class="text-right font-mono">{{
                  row.closePrice ? formatDecimal(row.closePrice) : '—'
                }}</TableCell>
                <TableCell class="text-right font-mono">{{ formatMinor(row.upStake) }}</TableCell>
                <TableCell class="text-right font-mono">{{ formatMinor(row.downStake) }}</TableCell>
                <TableCell class="text-right font-mono">{{ formatDecimal(row.payoutRate) }}</TableCell>
              </TableRow>
            </TableBody>
          </Table>
          <div v-if="!roundsLoading && rounds.length" class="border-t border-border p-3">
            <SharedPaginationControls
              :page="roundPages.page.value"
              :page-count="roundPages.pageCount.value"
              :disabled="roundsBusy"
              :next-disabled="!roundPages.hasNext.value || roundsBusy"
              @update:page="admin.roundsGoTo"
            />
          </div>
        </Card>
      </TabsContent>

      <TabsContent value="pool" class="space-y-3">
        <div class="flex flex-wrap items-center gap-3">
          <Select v-model="book">
            <SelectTrigger class="w-36" :aria-label="$t('admin.binary.pool.book')"
              ><SelectValue
            /></SelectTrigger>
            <SelectContent>
              <SelectItem value="real">{{ $t('admin.binary.pool.real') }}</SelectItem>
              <SelectItem value="paper">{{ $t('admin.binary.pool.paper') }}</SelectItem>
            </SelectContent>
          </Select>
          <Select v-model="days">
            <SelectTrigger
              class="w-40"
              :aria-label="$t('admin.binary.pool.days', { count: poolFilters.days })"
              ><SelectValue
            /></SelectTrigger>
            <SelectContent>
              <SelectItem v-for="value in POOL_DAYS" :key="value" :value="String(value)">{{
                $t('admin.binary.pool.days', { count: value })
              }}</SelectItem>
            </SelectContent>
          </Select>
          <p class="text-sm text-muted-foreground">{{ $t('admin.binary.pool.hint') }}</p>
        </div>
        <Card class="py-0">
          <SharedSpinner v-if="poolLoading" pane />
          <Table v-else-if="pool">
            <TableHeader>
              <TableRow>
                <TableHead>{{ $t('admin.binary.fields.code') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.binary.pool.orders') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.binary.pool.stake') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.binary.pool.paidOut') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.binary.pool.pnl') }}</TableHead>
                <TableHead class="text-right">{{ $t('admin.binary.pool.openStake') }}</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              <TableRow v-for="row in [...pool.symbols, pool.total]" :key="row.symbol">
                <TableCell class="font-mono font-semibold">{{
                  row === pool.total ? $t('admin.binary.pool.total') : row.symbol
                }}</TableCell>
                <TableCell class="text-right font-mono">{{ row.settledOrders }}</TableCell>
                <TableCell class="text-right font-mono">{{ formatMinor(row.settledStake) }}</TableCell>
                <TableCell class="text-right font-mono">{{ formatMinor(row.paidOut) }}</TableCell>
                <TableCell class="text-right font-mono font-semibold" :class="pnlClass(row.pnl)">{{
                  signed(row.pnl)
                }}</TableCell>
                <TableCell class="text-right font-mono">{{ formatMinor(row.openStake) }}</TableCell>
              </TableRow>
            </TableBody>
          </Table>
        </Card>
      </TabsContent>
    </Tabs>

    <AdminBinarySymbolDialog
      v-model:open="dialogOpen"
      :symbol="editing"
      :saving="saving"
      :error="errorMessage(saveFailure)"
      :save="admin.saveSymbol"
    />
  </section>
</template>
