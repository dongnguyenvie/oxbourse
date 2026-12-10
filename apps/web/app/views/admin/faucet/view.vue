<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { useHead, useI18n } from '#imports';
import { AdminConfirmDialog, useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import { formatUnits } from '~/features/admin-assets';
import { useAdminFaucet } from '~/features/admin-faucet';
import type { ApiFailure } from '~/core/api/api-errors';
import { pushAlert } from '~/core/shell/alerts-store';
import { Button } from '~/shared/ui/button';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Switch } from '~/shared/ui/switch';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';

/**
 * Demo faucet (FCT-20..22, OXB-11): the deploy flag (read only, it changes with a restart,
 * FCT-1), the pause switch for member top-ups (pausing asks first), issued totals per asset and
 * a staff grant, the last two only once the asset scales are read (XAD-35). The
 * API checks `exchange:faucet_grant` on every call; the audit rows are written server side.
 */
const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const { formatDateTime } = useAdminFormat();
const faucet = useAdminFaucet();
const { stats, scales, loading, busy, statsFailure, assetsFailure } = faucet;

useHead({ title: () => t('admin.faucet.title') });
onMounted(faucet.refresh);

const amountOf = (raw: string | null | undefined, asset: string) => {
  const scale = scales.value?.[asset];
  return raw == null || scale === undefined ? '—' : formatUnits(raw, scale);
};

const actionFailure = ref<ApiFailure | null>(null);
const paused = computed(() => stats.value?.paused === true);

const pauseFailure = ref<ApiFailure | null>(null);
const confirmingPause = ref(false);

async function setPaused(next: boolean) {
  pauseFailure.value = await faucet.setPaused(next);
  confirmingPause.value = false;
}

/** Pausing stops every member's top-ups, so it asks first; resuming does not. */
function togglePause(next: boolean) {
  if (next) confirmingPause.value = true;
  else void setPaused(false);
}

const memberId = ref('');
const asset = ref('');
const amount = ref('');
const grantAssets = computed(() => (stats.value?.assets ?? []).filter((a) => a.perRequestMax != null));
const grantable = computed(() => stats.value?.enabled === true);
watch(grantAssets, (list) => {
  if (!asset.value) asset.value = list[0]?.asset ?? '';
});
watch([memberId, asset, amount], () => faucet.resetKey());

async function grant() {
  actionFailure.value = await faucet.grant(memberId.value, asset.value, amount.value);
  if (actionFailure.value) return;
  pushAlert(t('admin.faucet.granted'), { status: 'success' });
  memberId.value = '';
  amount.value = '';
}
</script>

<template>
  <section class="w-full space-y-6">
    <header class="space-y-1">
      <h1 class="text-2xl font-extrabold">{{ $t('admin.faucet.title') }}</h1>
      <p class="text-sm text-muted-foreground">{{ $t('admin.faucet.description') }}</p>
    </header>

    <p v-if="statsFailure" class="text-sm text-destructive" role="alert">{{ errorMessage(statsFailure) }}</p>
    <p v-if="assetsFailure" class="text-sm text-destructive" role="alert">
      {{ errorMessage(assetsFailure) }}
    </p>

    <template v-if="stats">
      <div class="flex flex-wrap items-center gap-x-8 gap-y-3 rounded-lg border p-4">
        <div class="flex items-center gap-2 text-sm">
          <span class="text-muted-foreground">{{ $t('admin.faucet.flag') }}</span>
          <span class="font-medium">{{
            stats.enabled ? $t('admin.faucet.on') : $t('admin.faucet.off')
          }}</span>
        </div>
        <label class="flex items-center gap-2 text-sm">
          <span class="text-muted-foreground">{{ $t('admin.faucet.pause') }}</span>
          <Switch
            :model-value="paused"
            :disabled="busy"
            :aria-label="$t('admin.faucet.pause')"
            @update:model-value="(v: boolean) => togglePause(v)"
          />
        </label>
        <p v-if="paused" class="text-sm text-muted-foreground" role="status">
          {{
            $t('admin.faucet.pausedBy', {
              by: stats.pausedBy ?? '—',
              at: stats.pausedAt ? formatDateTime(stats.pausedAt) : '—',
            })
          }}
        </p>
      </div>
      <p v-if="pauseFailure" class="text-sm text-destructive" role="alert">
        {{ errorMessage(pauseFailure) }}
      </p>
      <p v-if="!stats.enabled" class="text-sm text-muted-foreground">{{ $t('admin.faucet.disabledNote') }}</p>

      <Table v-if="scales">
        <TableHeader>
          <TableRow>
            <TableHead>{{ $t('admin.faucet.columns.asset') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.faucet.columns.issued') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.faucet.columns.member') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.faucet.columns.staff') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.faucet.columns.grants') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.faucet.columns.perRequest') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.faucet.columns.daily') }}</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          <TableRow v-if="stats.assets.length === 0">
            <TableCell colspan="7" class="text-muted-foreground">{{ $t('admin.faucet.empty') }}</TableCell>
          </TableRow>
          <TableRow v-for="a in stats.assets" :key="a.assetId">
            <TableCell class="font-medium">{{ a.asset }}</TableCell>
            <TableCell class="text-right font-mono tabular-nums">{{ amountOf(a.issued, a.asset) }}</TableCell>
            <TableCell class="text-right font-mono tabular-nums">{{
              amountOf(a.memberIssued, a.asset)
            }}</TableCell>
            <TableCell class="text-right font-mono tabular-nums">{{
              amountOf(a.staffIssued, a.asset)
            }}</TableCell>
            <TableCell class="text-right font-mono tabular-nums">{{ a.grants }}</TableCell>
            <TableCell class="text-right font-mono tabular-nums">{{
              amountOf(a.perRequestMax, a.asset)
            }}</TableCell>
            <TableCell class="text-right font-mono tabular-nums">{{
              amountOf(a.dailyMax, a.asset)
            }}</TableCell>
          </TableRow>
        </TableBody>
      </Table>

      <form v-if="scales" class="space-y-3 rounded-lg border p-4" @submit.prevent="grant">
        <h2 class="text-base font-semibold">{{ $t('admin.faucet.grant.title') }}</h2>
        <div class="grid gap-3 md:grid-cols-3">
          <div class="grid gap-1">
            <Label for="faucet-member" class="text-xs text-muted-foreground">{{
              $t('admin.faucet.grant.member')
            }}</Label>
            <Input id="faucet-member" v-model="memberId" class="font-mono text-xs" autocomplete="off" />
          </div>
          <div class="grid gap-1">
            <Label class="text-xs text-muted-foreground">{{ $t('admin.faucet.grant.asset') }}</Label>
            <Select v-model="asset">
              <SelectTrigger :aria-label="$t('admin.faucet.grant.asset')"><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem v-for="a in grantAssets" :key="a.assetId" :value="a.asset">{{
                  a.asset
                }}</SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div class="grid gap-1">
            <Label for="faucet-amount" class="text-xs text-muted-foreground">{{
              $t('admin.faucet.grant.amount')
            }}</Label>
            <Input
              id="faucet-amount"
              v-model="amount"
              inputmode="decimal"
              class="font-mono tabular-nums"
              autocomplete="off"
            />
          </div>
        </div>
        <p class="text-xs text-muted-foreground">{{ $t('admin.faucet.grant.hint') }}</p>
        <p v-if="actionFailure" class="text-sm text-destructive" role="alert">
          {{ errorMessage(actionFailure) }}
        </p>
        <Button
          type="submit"
          :disabled="busy || !grantable || !memberId.trim() || !amount.trim() || !asset"
          >{{ $t('admin.faucet.grant.submit') }}</Button
        >
      </form>
    </template>
    <p v-else-if="loading" class="text-sm text-muted-foreground">{{ $t('admin.faucet.loading') }}</p>

    <AdminConfirmDialog
      v-model:open="confirmingPause"
      :title="$t('admin.faucet.pauseConfirm.title')"
      :body="$t('admin.faucet.pauseConfirm.body')"
      :confirm-label="$t('admin.faucet.pauseConfirm.confirm')"
      destructive
      :busy="busy"
      @confirm="setPaused(true)"
    />
  </section>
</template>
