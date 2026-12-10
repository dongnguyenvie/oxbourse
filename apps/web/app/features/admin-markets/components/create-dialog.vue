<script setup lang="ts">
import type { ActionResult, ApiFailure } from '~/core/api/api-errors';
import { useAdminErrorMessage } from '~/features/admin';
import type { AdminMarketAsset, AdminMarketInput, AdminMarketRow } from '../composables/use-admin-markets';
import { computed, ref, watch } from 'vue';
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
 * Create a spot market (XAD-21, SPT-10): the two assets of the registry, the tick, step and
 * minimum notional, and the fees. The API copies the asset scales and refuses sizes that make no
 * whole minor units.
 */
const props = defineProps<{
  assets: AdminMarketAsset[];
  create: (input: AdminMarketInput) => Promise<ActionResult<AdminMarketRow>>;
}>();
const open = defineModel<boolean>('open', { required: true });
const emit = defineEmits<{ created: [market: AdminMarketRow] }>();

const errorMessage = useAdminErrorMessage();
const enabledAssets = computed(() => props.assets.filter((asset) => asset.enabled));

const symbol = ref('');
const baseAssetId = ref('');
const quoteAssetId = ref('');
const tickSize = ref('');
const stepSize = ref('');
const minNotional = ref('0');
const priceBandBps = ref('1000');
const makerFeeBps = ref('10');
const takerFeeBps = ref('10');
const marketMaxSlippageBps = ref('500');
const saving = ref(false);
const failure = ref<ApiFailure | null>(null);

const codeOf = (id: string) => props.assets.find((asset) => asset.id === id)?.code ?? '';

watch([baseAssetId, quoteAssetId], () => {
  if (!baseAssetId.value || !quoteAssetId.value) return;
  const suggestion = `${codeOf(baseAssetId.value)}${codeOf(quoteAssetId.value)}`;
  if (!symbol.value || symbol.value === lastSuggestion) symbol.value = suggestion;
  lastSuggestion = suggestion;
});
let lastSuggestion = '';

watch(open, (isOpen) => {
  if (!isOpen) return;
  symbol.value = '';
  lastSuggestion = '';
  baseAssetId.value = '';
  quoteAssetId.value = '';
  tickSize.value = '';
  stepSize.value = '';
  minNotional.value = '0';
  priceBandBps.value = '1000';
  makerFeeBps.value = '10';
  takerFeeBps.value = '10';
  marketMaxSlippageBps.value = '500';
  failure.value = null;
});

const bps = (value: string) => /^\d+$/.test(value.trim()) && Number(value) <= 10000;
const valid = computed(
  () =>
    /^[A-Z0-9]{1,20}$/.test(symbol.value) &&
    !!baseAssetId.value &&
    !!quoteAssetId.value &&
    baseAssetId.value !== quoteAssetId.value &&
    !!tickSize.value.trim() &&
    !!stepSize.value.trim() &&
    !!minNotional.value.trim() &&
    [priceBandBps, makerFeeBps, takerFeeBps, marketMaxSlippageBps].every((field) => bps(field.value)),
);

async function submit() {
  if (!valid.value) return;
  saving.value = true;
  const result = await props.create({
    symbol: symbol.value,
    baseAssetId: baseAssetId.value,
    quoteAssetId: quoteAssetId.value,
    tickSize: tickSize.value.trim(),
    stepSize: stepSize.value.trim(),
    minNotional: minNotional.value.trim(),
    priceBandBps: Number(priceBandBps.value),
    makerFeeBps: Number(makerFeeBps.value),
    takerFeeBps: Number(takerFeeBps.value),
    marketMaxSlippageBps: Number(marketMaxSlippageBps.value),
  });
  saving.value = false;
  failure.value = result.failure;
  if (result.data) {
    open.value = false;
    emit('created', result.data);
  }
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-lg">
      <DialogHeader>
        <DialogTitle>{{ $t('admin.markets.create.title') }}</DialogTitle>
        <DialogDescription>{{ $t('admin.markets.create.body') }}</DialogDescription>
      </DialogHeader>

      <form class="grid gap-4" @submit.prevent="submit">
        <div class="grid grid-cols-2 gap-3">
          <div class="grid gap-2">
            <Label for="admin-market-base">{{ $t('admin.markets.fields.baseAsset') }}</Label>
            <Select v-model="baseAssetId">
              <SelectTrigger id="admin-market-base" class="w-full"><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem v-for="asset in enabledAssets" :key="asset.id" :value="asset.id">{{
                  asset.code
                }}</SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div class="grid gap-2">
            <Label for="admin-market-quote">{{ $t('admin.markets.fields.quoteAsset') }}</Label>
            <Select v-model="quoteAssetId">
              <SelectTrigger id="admin-market-quote" class="w-full"><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem v-for="asset in enabledAssets" :key="asset.id" :value="asset.id">{{
                  asset.code
                }}</SelectItem>
              </SelectContent>
            </Select>
          </div>
        </div>
        <div class="grid gap-2">
          <Label for="admin-market-symbol">{{ $t('admin.markets.fields.symbol') }}</Label>
          <Input
            id="admin-market-symbol"
            :model-value="symbol"
            class="font-mono uppercase"
            maxlength="20"
            autocomplete="off"
            required
            @update:model-value="symbol = String($event).trim().toUpperCase()"
          />
        </div>
        <div class="grid grid-cols-3 gap-3">
          <div class="grid gap-2">
            <Label for="admin-market-tick">{{ $t('admin.markets.fields.tickSize') }}</Label>
            <Input
              id="admin-market-tick"
              v-model="tickSize"
              class="font-mono"
              inputmode="decimal"
              placeholder="0.01"
              required
            />
          </div>
          <div class="grid gap-2">
            <Label for="admin-market-step">{{ $t('admin.markets.fields.stepSize') }}</Label>
            <Input
              id="admin-market-step"
              v-model="stepSize"
              class="font-mono"
              inputmode="decimal"
              placeholder="0.00001"
              required
            />
          </div>
          <div class="grid gap-2">
            <Label for="admin-market-notional">{{ $t('admin.markets.fields.minNotional') }}</Label>
            <Input
              id="admin-market-notional"
              v-model="minNotional"
              class="font-mono"
              inputmode="decimal"
              required
            />
          </div>
        </div>
        <div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
          <div class="grid gap-2">
            <Label for="admin-market-maker">{{ $t('admin.markets.fields.makerFeeBps') }}</Label>
            <Input id="admin-market-maker" v-model="makerFeeBps" class="font-mono" inputmode="numeric" />
          </div>
          <div class="grid gap-2">
            <Label for="admin-market-taker">{{ $t('admin.markets.fields.takerFeeBps') }}</Label>
            <Input id="admin-market-taker" v-model="takerFeeBps" class="font-mono" inputmode="numeric" />
          </div>
          <div class="grid gap-2">
            <Label for="admin-market-band">{{ $t('admin.markets.fields.priceBandBps') }}</Label>
            <Input id="admin-market-band" v-model="priceBandBps" class="font-mono" inputmode="numeric" />
          </div>
          <div class="grid gap-2">
            <Label for="admin-market-slippage">{{ $t('admin.markets.fields.marketMaxSlippageBps') }}</Label>
            <Input
              id="admin-market-slippage"
              v-model="marketMaxSlippageBps"
              class="font-mono"
              inputmode="numeric"
            />
          </div>
        </div>
        <SharedFormError v-if="failure" :message="errorMessage(failure)" />
        <DialogFooter class="gap-2">
          <Button type="button" variant="outline" @click="open = false">{{
            $t('admin.actions.cancel')
          }}</Button>
          <Button type="submit" :disabled="!valid || saving">{{ $t('admin.markets.create.submit') }}</Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>
