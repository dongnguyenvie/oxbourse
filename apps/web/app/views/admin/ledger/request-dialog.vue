<script setup lang="ts">
import {
  ADJUSTMENT_SIDES,
  LEDGER_BOOKS,
  LEDGER_WALLET_TYPES,
  type AdjustmentRequestForm,
  type AdminLedgerAdjustment,
} from '~/features/admin-ledger';
import { useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import type { ActionResult, ApiFailure } from '~/core/api/api-errors';
import { computed, reactive, ref, watch } from 'vue';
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
import { Textarea } from '~/shared/ui/textarea';

/** A new four-eyes adjustment request (XAD-31): nothing is posted until a second staff member approves. */
const props = defineProps<{
  submit: (form: AdjustmentRequestForm) => Promise<ActionResult<AdminLedgerAdjustment>>;
}>();
const open = defineModel<boolean>('open', { required: true });

const errorMessage = useAdminErrorMessage();
const { formatEnum } = useAdminFormat();

const empty = (): AdjustmentRequestForm => ({
  memberId: '',
  assetId: '',
  book: 'real',
  walletType: 'spot',
  side: 'credit',
  amount: '',
  reason: '',
});
const form = reactive<AdjustmentRequestForm>(empty());
const busy = ref(false);
const failure = ref<ApiFailure | null>(null);

watch(open, (value) => {
  if (value) {
    Object.assign(form, empty());
    failure.value = null;
  }
});

const valid = computed(
  () =>
    form.memberId.trim() !== '' &&
    form.assetId.trim() !== '' &&
    /^[1-9]\d*$/.test(form.amount.trim()) &&
    form.reason.trim() !== '',
);

async function send() {
  busy.value = true;
  const result = await props.submit(form);
  busy.value = false;
  failure.value = result.failure;
  if (!result.failure) open.value = false;
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-lg">
      <DialogHeader>
        <DialogTitle>{{ $t('admin.ledger.adjustments.new') }}</DialogTitle>
        <DialogDescription>{{ $t('admin.ledger.adjustments.requestHint') }}</DialogDescription>
      </DialogHeader>
      <form class="grid gap-3" @submit.prevent="send">
        <div class="grid gap-1">
          <Label for="adj-member" class="text-xs text-muted-foreground">{{
            $t('admin.ledger.memberId')
          }}</Label>
          <Input
            id="adj-member"
            v-model="form.memberId"
            class="font-mono"
            :placeholder="$t('admin.ledger.idPlaceholder')"
          />
        </div>
        <div class="grid gap-1">
          <Label for="adj-asset" class="text-xs text-muted-foreground">{{
            $t('admin.ledger.assetId')
          }}</Label>
          <Input
            id="adj-asset"
            v-model="form.assetId"
            class="font-mono"
            :placeholder="$t('admin.ledger.idPlaceholder')"
          />
        </div>
        <div class="grid grid-cols-3 gap-3">
          <div class="grid gap-1">
            <Label class="text-xs text-muted-foreground">{{ $t('admin.ledger.columns.book') }}</Label>
            <Select v-model="form.book">
              <SelectTrigger :aria-label="$t('admin.ledger.columns.book')"><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem v-for="b in LEDGER_BOOKS" :key="b" :value="b">{{
                  formatEnum('admin.ledger.enums.book', b)
                }}</SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div class="grid gap-1">
            <Label class="text-xs text-muted-foreground">{{ $t('admin.ledger.columns.wallet') }}</Label>
            <Select v-model="form.walletType">
              <SelectTrigger :aria-label="$t('admin.ledger.columns.wallet')"><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem v-for="w in LEDGER_WALLET_TYPES" :key="w" :value="w">{{
                  formatEnum('admin.ledger.enums.wallet', w)
                }}</SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div class="grid gap-1">
            <Label class="text-xs text-muted-foreground">{{ $t('admin.ledger.columns.side') }}</Label>
            <Select v-model="form.side">
              <SelectTrigger :aria-label="$t('admin.ledger.columns.side')"><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem v-for="s in ADJUSTMENT_SIDES" :key="s" :value="s">{{
                  formatEnum('admin.ledger.enums.adjustmentSide', s)
                }}</SelectItem>
              </SelectContent>
            </Select>
          </div>
        </div>
        <div class="grid gap-1">
          <Label for="adj-amount" class="text-xs text-muted-foreground">{{
            $t('admin.ledger.adjustments.amountMinor')
          }}</Label>
          <Input id="adj-amount" v-model="form.amount" inputmode="numeric" class="font-mono tabular-nums" />
        </div>
        <div class="grid gap-1">
          <Label for="adj-reason" class="text-xs text-muted-foreground">{{
            $t('admin.ledger.columns.reason')
          }}</Label>
          <Textarea id="adj-reason" v-model="form.reason" maxlength="500" rows="3" />
        </div>
        <p v-if="failure" class="text-sm text-destructive">{{ errorMessage(failure) }}</p>
        <DialogFooter class="gap-2">
          <Button type="button" variant="outline" :disabled="busy" @click="open = false">{{
            $t('admin.actions.cancel')
          }}</Button>
          <Button type="submit" :disabled="busy || !valid">{{
            $t('admin.ledger.adjustments.submit')
          }}</Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>
