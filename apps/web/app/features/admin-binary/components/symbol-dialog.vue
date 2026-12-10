<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { ActionResult } from '~/core/api/api-errors';
import { pushAlert } from '~/core/shell/alerts-store';
import { useI18n } from '#imports';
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
import { Switch } from '~/shared/ui/switch';
import { formatDecimal, formatMinor, parseMinor } from '../composables/binary-money';
import type { BinarySymbolEdit, BinarySymbolRow } from '../composables/use-binary-admin';

/** Edit one symbol (XAD-24): payout rate, stake limits, exposure, enabled. Amounts in USDT. */
const props = defineProps<{
  symbol: BinarySymbolRow | null;
  saving: boolean;
  /** Translated failure of the last save. */
  error: string | null;
  save: (id: string, edit: BinarySymbolEdit) => Promise<ActionResult<BinarySymbolRow>>;
}>();
const open = defineModel<boolean>('open', { required: true });

const { t } = useI18n();
const payoutRate = ref('');
const minStake = ref('');
const maxStake = ref('');
const maxExposure = ref('');
const enabled = ref(true);
const invalid = ref(false);

watch(
  () => props.symbol,
  (symbol) => {
    if (!symbol) return;
    payoutRate.value = formatDecimal(symbol.payoutRate);
    minStake.value = formatMinor(symbol.minStake).replaceAll(',', '');
    maxStake.value = formatMinor(symbol.maxStake).replaceAll(',', '');
    maxExposure.value = formatMinor(symbol.maxExposure).replaceAll(',', '');
    enabled.value = symbol.enabled;
    invalid.value = false;
  },
  { immediate: true },
);

const rateOk = computed(
  () => /^(0(\.\d{1,4})?|1(\.0{1,4})?)$/.test(payoutRate.value) && Number(payoutRate.value) > 0,
);

async function submit() {
  if (!props.symbol) return;
  const min = parseMinor(minStake.value);
  const max = parseMinor(maxStake.value);
  const exposure = parseMinor(maxExposure.value);
  if (!rateOk.value || !min || !max || !exposure) {
    invalid.value = true;
    return;
  }
  invalid.value = false;
  const result = await props.save(props.symbol.id, {
    payoutRate: payoutRate.value,
    minStake: min,
    maxStake: max,
    maxExposure: exposure,
    enabled: enabled.value,
  });
  if (!result.failure) {
    pushAlert(t('admin.binary.saved', { code: result.data.code }), { status: 'success' });
    open.value = false;
  }
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md">
      <DialogHeader>
        <DialogTitle>{{ symbol?.code }}</DialogTitle>
        <DialogDescription>{{ $t('admin.binary.editHint') }}</DialogDescription>
      </DialogHeader>
      <form class="space-y-3" @submit.prevent="submit">
        <div class="space-y-1.5">
          <Label for="binary-payout">{{ $t('admin.binary.fields.payoutRate') }}</Label>
          <Input id="binary-payout" v-model="payoutRate" inputmode="decimal" class="font-mono" />
        </div>
        <div class="grid grid-cols-2 gap-3">
          <div class="space-y-1.5">
            <Label for="binary-min">{{ $t('admin.binary.fields.minStake') }}</Label>
            <Input id="binary-min" v-model="minStake" inputmode="decimal" class="font-mono" />
          </div>
          <div class="space-y-1.5">
            <Label for="binary-max">{{ $t('admin.binary.fields.maxStake') }}</Label>
            <Input id="binary-max" v-model="maxStake" inputmode="decimal" class="font-mono" />
          </div>
        </div>
        <div class="space-y-1.5">
          <Label for="binary-exposure">{{ $t('admin.binary.fields.maxExposure') }}</Label>
          <Input id="binary-exposure" v-model="maxExposure" inputmode="decimal" class="font-mono" />
        </div>
        <div class="flex items-center gap-2">
          <Switch id="binary-enabled" v-model="enabled" />
          <Label for="binary-enabled">{{ $t('admin.binary.fields.enabled') }}</Label>
        </div>
        <SharedFormError v-if="invalid" :message="$t('admin.binary.invalid')" />
        <SharedFormError v-else-if="error" :message="error" />
        <DialogFooter class="gap-2">
          <Button type="button" variant="outline" :disabled="saving" @click="open = false">{{
            $t('admin.actions.cancel')
          }}</Button>
          <Button type="submit" :disabled="saving">{{ $t('admin.actions.save') }}</Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>
