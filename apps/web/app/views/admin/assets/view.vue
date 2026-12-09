<script setup lang="ts">
import { Pencil, Plus } from 'lucide-vue-next';
import { AdminConfirmDialog, useAdminErrorMessage } from '~/features/admin';
import { formatUnits, useAdminAssets, type AdminAsset } from '~/features/admin-assets';
import type { NetworkBody } from '~/core/api/__generated__/admin/models';
import { computed, onMounted, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Alert, AlertDescription } from '~/shared/ui/alert';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { Switch } from '~/shared/ui/switch';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import AssetDialog from './asset-dialog.vue';
import NetworkDialog from './network-dialog.vue';

/**
 * Assets and networks (XAD-12, WAL-4, `exchange:assets_write`): every asset with its networks.
 * Turning anything off asks first; turning on is immediate. The API audits every write.
 */
const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const registry = useAdminAssets();
const { assets, loading, saving, failure } = registry;

useHead({ title: () => t('admin.assets.title') });
onMounted(registry.refresh);

const addAssetOpen = ref(false);
const networkDialog = ref<{ asset: AdminAsset; network: NetworkBody | null } | null>(null);
const networkOpen = computed({
  get: () => networkDialog.value !== null,
  set: (open) => {
    if (!open) networkDialog.value = null;
  },
});

type Flag = 'enabled' | 'depositEnabled' | 'withdrawEnabled';
interface Toggle {
  asset: AdminAsset;
  network: NetworkBody | null;
  flag: Flag;
  label: string;
}
const pending = ref<Toggle | null>(null);
const confirmOpen = computed({
  get: () => pending.value !== null,
  set: (open) => {
    if (!open) pending.value = null;
  },
});

function toggle(asset: AdminAsset, network: NetworkBody | null, flag: Flag, value: boolean) {
  const label = t(`admin.assets.flag.${flag}`);
  if (value) void apply({ asset, network, flag, label }, true);
  else pending.value = { asset, network, flag, label };
}

async function apply(change: Toggle, value: boolean) {
  const failed = change.network
    ? await registry.updateNetwork(change.asset.id, change.network.id, { [change.flag]: value })
    : await registry.updateAsset(change.asset.id, { enabled: value });
  pending.value = null;
  if (!failed) {
    pushAlert(
      t(value ? 'admin.assets.switchedOn' : 'admin.assets.switchedOff', {
        what: change.network
          ? `${change.asset.code} · ${change.network.chainId} · ${change.label}`
          : `${change.asset.code} · ${change.label}`,
      }),
      { status: 'success' },
    );
  }
}

const shortAddress = (a?: string | null) => (a ? `${a.slice(0, 8)}…${a.slice(-6)}` : '—');
</script>

<template>
  <section class="w-full space-y-4">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <h1 class="text-2xl font-extrabold">{{ $t('admin.assets.title') }}</h1>
      <Button @click="addAssetOpen = true"><Plus class="size-4" />{{ $t('admin.assets.addAsset') }}</Button>
    </div>

    <Alert v-if="failure" variant="destructive">
      <AlertDescription>{{ errorMessage(failure) }}</AlertDescription>
    </Alert>

    <SharedSpinner v-if="loading" pane />
    <p v-else-if="!assets.length" class="text-sm text-muted-foreground">{{ $t('admin.assets.empty') }}</p>

    <Card v-for="asset in assets" :key="asset.id" class="gap-0 py-0">
      <div class="flex flex-wrap items-center gap-3 border-b px-4 py-3">
        <span class="font-mono text-base font-semibold">{{ asset.code }}</span>
        <span class="text-sm text-muted-foreground">{{ asset.name }}</span>
        <Badge variant="outline" class="font-mono">{{ $t('admin.assets.scale', { n: asset.scale }) }}</Badge>
        <Badge v-if="!asset.enabled" variant="soft" tone="warning">{{ $t('admin.assets.disabled') }}</Badge>
        <div class="ml-auto flex items-center gap-3">
          <label class="flex items-center gap-2 text-sm">
            <Switch
              :model-value="asset.enabled"
              :disabled="saving"
              :aria-label="$t('admin.assets.flag.enabled')"
              @update:model-value="(v: boolean) => toggle(asset, null, 'enabled', v)"
            />
            {{ $t('admin.assets.flag.enabled') }}
          </label>
          <Button variant="outline" size="sm" @click="networkDialog = { asset, network: null }">
            <Plus class="size-4" />{{ $t('admin.assets.addNetwork') }}
          </Button>
        </div>
      </div>
      <p v-if="!asset.networks.length" class="px-4 py-3 text-sm text-muted-foreground">
        {{ $t('admin.assets.noNetworks') }}
      </p>
      <Table v-else>
        <TableHeader>
          <TableRow>
            <TableHead>{{ $t('admin.assets.columns.network') }}</TableHead>
            <TableHead class="hidden md:table-cell">{{ $t('admin.assets.columns.contract') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.assets.columns.decimals') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.assets.columns.minDeposit') }}</TableHead>
            <TableHead class="hidden text-right lg:table-cell">{{
              $t('admin.assets.columns.minWithdraw')
            }}</TableHead>
            <TableHead class="hidden text-right lg:table-cell">{{
              $t('admin.assets.columns.maxWithdraw')
            }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.assets.columns.fee') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.assets.columns.confirmations') }}</TableHead>
            <TableHead>{{ $t('admin.assets.flag.depositEnabled') }}</TableHead>
            <TableHead>{{ $t('admin.assets.flag.withdrawEnabled') }}</TableHead>
            <TableHead class="w-10"
              ><span class="sr-only">{{ $t('admin.assets.edit') }}</span></TableHead
            >
          </TableRow>
        </TableHeader>
        <TableBody>
          <TableRow v-for="n in asset.networks" :key="n.id">
            <TableCell>
              <div class="font-mono tabular-nums">{{ n.chainId }}</div>
              <div class="text-xs text-muted-foreground">{{ $t(`admin.assets.kind.${n.kind}`) }}</div>
            </TableCell>
            <TableCell class="hidden font-mono text-xs md:table-cell" :title="n.contractAddress ?? ''">{{
              shortAddress(n.contractAddress)
            }}</TableCell>
            <TableCell class="text-right font-mono tabular-nums">{{ n.decimals }}</TableCell>
            <TableCell class="text-right font-mono tabular-nums">{{
              formatUnits(n.minDeposit, n.decimals)
            }}</TableCell>
            <TableCell class="hidden text-right font-mono tabular-nums lg:table-cell">{{
              formatUnits(n.minWithdraw, n.decimals)
            }}</TableCell>
            <TableCell class="hidden text-right font-mono tabular-nums lg:table-cell">{{
              n.maxWithdraw ? formatUnits(n.maxWithdraw, n.decimals) : '—'
            }}</TableCell>
            <TableCell class="text-right font-mono tabular-nums">{{
              formatUnits(n.withdrawFee, n.decimals)
            }}</TableCell>
            <TableCell class="text-right font-mono tabular-nums">{{ n.confirmations }}</TableCell>
            <TableCell>
              <Switch
                :model-value="n.depositEnabled"
                :disabled="saving"
                :aria-label="`${asset.code} ${n.chainId} ${$t('admin.assets.flag.depositEnabled')}`"
                @update:model-value="(v: boolean) => toggle(asset, n, 'depositEnabled', v)"
              />
            </TableCell>
            <TableCell>
              <Switch
                :model-value="n.withdrawEnabled"
                :disabled="saving"
                :aria-label="`${asset.code} ${n.chainId} ${$t('admin.assets.flag.withdrawEnabled')}`"
                @update:model-value="(v: boolean) => toggle(asset, n, 'withdrawEnabled', v)"
              />
            </TableCell>
            <TableCell>
              <Button
                variant="ghost"
                size="icon"
                :aria-label="$t('admin.assets.edit')"
                @click="networkDialog = { asset, network: n }"
              >
                <Pencil class="size-4" />
              </Button>
            </TableCell>
          </TableRow>
        </TableBody>
      </Table>
    </Card>

    <AssetDialog v-model:open="addAssetOpen" :create="registry.createAsset" :saving="saving" />
    <NetworkDialog
      v-if="networkDialog"
      v-model:open="networkOpen"
      :asset="networkDialog.asset"
      :network="networkDialog.network"
      :create="registry.createNetwork"
      :update="registry.updateNetwork"
      :saving="saving"
    />

    <AdminConfirmDialog
      v-model:open="confirmOpen"
      :title="$t('admin.assets.confirm.title')"
      :body="
        pending
          ? $t(pending.network ? 'admin.assets.confirm.networkBody' : 'admin.assets.confirm.assetBody', {
              asset: pending.asset.code,
              chain: pending.network?.chainId ?? '',
              flag: pending.label,
            })
          : ''
      "
      :confirm-label="$t('admin.assets.confirm.action')"
      destructive
      :busy="saving"
      @confirm="pending && apply(pending, false)"
    />
  </section>
</template>
