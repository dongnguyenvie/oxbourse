<script setup lang="ts">
import { MAX_CONFIRMATIONS } from '@repo/core';
import { computed, reactive, ref, watch } from 'vue';
import { useAdminErrorMessage } from '~/features/admin';
import { formatUnits, parseUnits, type AdminAsset } from '~/features/admin-assets';
import type {
  AdminCreateAssetNetworkRequest,
  AdminUpdateAssetNetworkRequest,
  NetworkBody,
} from '~/core/api/__generated__/admin/models';
import type { ApiFailure } from '~/core/api/api-errors';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '~/shared/ui/dialog';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';

/**
 * Add a network to an asset, or edit one (WAL-8). A new network starts with deposits and
 * withdrawals off. Chain, kind, contract and decimals are fixed once created (WAL-3); amounts are
 * typed in whole tokens and sent in the chain's smallest unit.
 */
const props = defineProps<{
  asset: AdminAsset;
  network: NetworkBody | null;
  create: (assetId: string, body: AdminCreateAssetNetworkRequest) => Promise<ApiFailure | null>;
  update: (
    assetId: string,
    networkId: string,
    body: AdminUpdateAssetNetworkRequest,
  ) => Promise<ApiFailure | null>;
  saving: boolean;
}>();
const open = defineModel<boolean>('open', { required: true });
const errorMessage = useAdminErrorMessage();

const editing = computed(() => props.network !== null);
const failure = ref<ApiFailure | null>(null);

const draft = reactive({
  chainId: '11155111',
  kind: 'erc20',
  contractAddress: '',
  decimals: '6',
  minDeposit: '0',
  minWithdraw: '0',
  maxWithdraw: '',
  withdrawFee: '0',
  confirmations: '12',
});

watch(
  () => [open.value, props.network] as const,
  ([now, n]) => {
    if (!now) return;
    failure.value = null;
    if (n) {
      Object.assign(draft, {
        chainId: String(n.chainId),
        kind: n.kind,
        contractAddress: n.contractAddress ?? '',
        decimals: String(n.decimals),
        minDeposit: formatUnits(n.minDeposit, n.decimals),
        minWithdraw: formatUnits(n.minWithdraw, n.decimals),
        maxWithdraw: n.maxWithdraw ? formatUnits(n.maxWithdraw, n.decimals) : '',
        withdrawFee: formatUnits(n.withdrawFee, n.decimals),
        confirmations: String(n.confirmations),
      });
    } else {
      Object.assign(draft, {
        chainId: '11155111',
        kind: 'erc20',
        contractAddress: '',
        decimals: '6',
        minDeposit: '0',
        minWithdraw: '0',
        maxWithdraw: '',
        withdrawFee: '0',
        confirmations: '12',
      });
    }
  },
  { immediate: true },
);

const decimals = computed(() => (/^\d{1,2}$/.test(draft.decimals) ? Number(draft.decimals) : NaN));
const raw = computed(() => {
  const d = decimals.value;
  const units = (text: string) => (Number.isNaN(d) ? null : parseUnits(text, d));
  return {
    minDeposit: units(draft.minDeposit),
    minWithdraw: units(draft.minWithdraw),
    maxWithdraw: draft.maxWithdraw.trim() ? units(draft.maxWithdraw) : undefined,
    withdrawFee: units(draft.withdrawFee),
  };
});
const confirmations = computed(() =>
  /^\d{1,2}$/.test(draft.confirmations) ? Number(draft.confirmations) : NaN,
);

const valid = computed(() => {
  const r = raw.value;
  const limits =
    r.minDeposit !== null && r.minWithdraw !== null && r.withdrawFee !== null && r.maxWithdraw !== null;
  const cap =
    r.maxWithdraw === undefined || r.maxWithdraw === null || r.minWithdraw === null
      ? true
      : BigInt(r.maxWithdraw) >= BigInt(r.minWithdraw);
  const confs = confirmations.value >= 0 && confirmations.value <= MAX_CONFIRMATIONS;
  if (editing.value) return limits && cap && confs;
  const chain = /^\d{1,18}$/.test(draft.chainId) && Number(draft.chainId) > 0;
  const contract =
    draft.kind === 'native' ? !draft.contractAddress : /^0x[0-9a-f]{40}$/.test(draft.contractAddress);
  return limits && cap && confs && chain && contract && decimals.value >= 0 && decimals.value <= 36;
});

async function submit() {
  const r = raw.value;
  if (props.network) {
    failure.value = await props.update(props.asset.id, props.network.id, {
      minDeposit: r.minDeposit!,
      minWithdraw: r.minWithdraw!,
      maxWithdraw: r.maxWithdraw ?? null,
      withdrawFee: r.withdrawFee!,
      confirmations: confirmations.value,
    });
  } else {
    failure.value = await props.create(props.asset.id, {
      chainId: Number(draft.chainId),
      kind: draft.kind,
      contractAddress: draft.kind === 'native' ? null : draft.contractAddress,
      decimals: decimals.value,
      minDeposit: r.minDeposit!,
      minWithdraw: r.minWithdraw!,
      maxWithdraw: r.maxWithdraw ?? null,
      withdrawFee: r.withdrawFee!,
      confirmations: confirmations.value,
    });
  }
  if (!failure.value) open.value = false;
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-lg">
      <DialogHeader>
        <DialogTitle>{{
          $t(editing ? 'admin.assets.editNetwork' : 'admin.assets.addNetwork') + ' · ' + asset.code
        }}</DialogTitle>
        <DialogDescription>{{
          $t(editing ? 'admin.assets.editNetworkHint' : 'admin.assets.addNetworkHint')
        }}</DialogDescription>
      </DialogHeader>
      <form class="grid gap-3 sm:grid-cols-2" @submit.prevent="valid && submit()">
        <div class="space-y-1.5">
          <Label for="net-chain">{{ $t('admin.assets.fields.chainId') }}</Label>
          <Input
            id="net-chain"
            v-model="draft.chainId"
            class="font-mono"
            :disabled="editing"
            inputmode="numeric"
          />
        </div>
        <div class="space-y-1.5">
          <Label>{{ $t('admin.assets.fields.kind') }}</Label>
          <Select v-model="draft.kind" :disabled="editing">
            <SelectTrigger class="w-full" :aria-label="$t('admin.assets.fields.kind')"
              ><SelectValue
            /></SelectTrigger>
            <SelectContent>
              <SelectItem value="native">{{ $t('admin.assets.kind.native') }}</SelectItem>
              <SelectItem value="erc20">{{ $t('admin.assets.kind.erc20') }}</SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div v-if="draft.kind === 'erc20'" class="space-y-1.5 sm:col-span-2">
          <Label for="net-contract">{{ $t('admin.assets.fields.contract') }}</Label>
          <Input
            id="net-contract"
            :model-value="draft.contractAddress"
            class="font-mono text-xs"
            :disabled="editing"
            :placeholder="'0x' + '…'"
            autocomplete="off"
            @update:model-value="draft.contractAddress = String($event).trim().toLowerCase()"
          />
          <p class="text-xs text-muted-foreground">{{ $t('admin.assets.fields.contractHint') }}</p>
        </div>
        <div class="space-y-1.5">
          <Label for="net-decimals">{{ $t('admin.assets.fields.decimals') }}</Label>
          <Input
            id="net-decimals"
            v-model="draft.decimals"
            class="font-mono"
            :disabled="editing"
            inputmode="numeric"
            maxlength="2"
          />
        </div>
        <div class="space-y-1.5">
          <Label for="net-confs">{{ $t('admin.assets.fields.confirmations') }}</Label>
          <Input id="net-confs" v-model="draft.confirmations" class="font-mono" inputmode="numeric" />
        </div>
        <div class="space-y-1.5">
          <Label for="net-min-dep">{{ $t('admin.assets.fields.minDeposit') }}</Label>
          <Input id="net-min-dep" v-model="draft.minDeposit" class="font-mono" inputmode="decimal" />
        </div>
        <div class="space-y-1.5">
          <Label for="net-fee">{{ $t('admin.assets.fields.withdrawFee') }}</Label>
          <Input id="net-fee" v-model="draft.withdrawFee" class="font-mono" inputmode="decimal" />
        </div>
        <div class="space-y-1.5">
          <Label for="net-min-wd">{{ $t('admin.assets.fields.minWithdraw') }}</Label>
          <Input id="net-min-wd" v-model="draft.minWithdraw" class="font-mono" inputmode="decimal" />
        </div>
        <div class="space-y-1.5">
          <Label for="net-max-wd">{{ $t('admin.assets.fields.maxWithdraw') }}</Label>
          <Input
            id="net-max-wd"
            v-model="draft.maxWithdraw"
            class="font-mono"
            inputmode="decimal"
            :placeholder="$t('admin.assets.fields.noCap')"
          />
        </div>
        <SharedFormError class="sm:col-span-2" :message="errorMessage(failure)" />
        <DialogFooter class="gap-2 sm:col-span-2">
          <Button type="button" variant="outline" :disabled="saving" @click="open = false">{{
            $t('admin.actions.cancel')
          }}</Button>
          <Button type="submit" :disabled="!valid || saving">{{
            $t(editing ? 'admin.assets.save' : 'admin.assets.addNetwork')
          }}</Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>
