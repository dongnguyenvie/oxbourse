<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from '#imports';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { pushAlert } from '~/core/shell/alerts-store';
import type { FuturesPosition } from '~/core/api/__generated__/member/models';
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
import { Tabs, TabsList, TabsTrigger } from '~/shared/ui/tabs';
import { formatScaled, marginIssue } from '../margin-input';
import { usePositionActions } from '../composables/use-position-actions';

/**
 * XUI-14: add margin to or remove margin from an open isolated position (RSK-10, RSK-11). The
 * form checks the amount on scaled integers (an add against the futures wallet's available
 * balance); how much can be removed is the server's answer (`INSUFFICIENT_MARGIN`).
 */
const props = defineProps<{
  position: FuturesPosition | null;
  settleCode: string;
  settleScale: number;
  availableMinor: bigint;
}>();
const open = defineModel<boolean>('open', { required: true });
const emit = defineEmits<{ done: [] }>();

const { t } = useI18n();
const futuresError = useErrorMessage('futuresPositions');
const actions = usePositionActions();
const type = ref<'ADD' | 'REMOVE'>('ADD');
const amount = ref('');
const touched = ref(false);

const issue = computed(() => marginIssue(type.value, amount.value, props.settleScale, props.availableMinor));

watch(open, (isOpen) => {
  if (!isOpen) return;
  type.value = 'ADD';
  amount.value = '';
  touched.value = false;
  actions.reset();
});
watch([type, amount], () => actions.reset());

async function confirm() {
  touched.value = true;
  if (!props.position || issue.value) return;
  const out = await actions.adjustMargin(props.position.symbol, type.value, amount.value);
  if (!out) return;
  pushAlert(t(`futuresPositions.margin.done.${type.value}`), { status: 'success' });
  open.value = false;
  emit('done');
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent v-if="position" class="max-w-md rounded-xl">
      <DialogHeader>
        <DialogTitle>{{ $t('futuresPositions.margin.title', { symbol: position.symbol }) }}</DialogTitle>
        <DialogDescription>{{ $t('futuresPositions.margin.body') }}</DialogDescription>
      </DialogHeader>
      <Tabs v-model="type">
        <TabsList>
          <TabsTrigger value="ADD">{{ $t('futuresPositions.margin.add') }}</TabsTrigger>
          <TabsTrigger value="REMOVE">{{ $t('futuresPositions.margin.remove') }}</TabsTrigger>
        </TabsList>
      </Tabs>
      <dl class="grid grid-cols-2 gap-x-4 gap-y-1 text-sm">
        <dt class="text-muted-foreground">{{ $t('futuresPositions.col.margin') }}</dt>
        <dd class="text-right font-mono tabular-nums">{{ position.margin }} {{ settleCode }}</dd>
        <dt class="text-muted-foreground">{{ $t('futuresPositions.col.liquidation') }}</dt>
        <dd class="text-right font-mono tabular-nums">{{ position.liquidationPrice ?? '—' }}</dd>
        <template v-if="type === 'ADD'">
          <dt class="text-muted-foreground">{{ $t('futuresPositions.margin.available') }}</dt>
          <dd class="text-right font-mono tabular-nums">
            {{ formatScaled(availableMinor, settleScale) }} {{ settleCode }}
          </dd>
        </template>
      </dl>
      <div class="grid gap-1">
        <Label for="margin-amount">{{ $t('futuresPositions.margin.amount', { asset: settleCode }) }}</Label>
        <Input id="margin-amount" v-model="amount" inputmode="decimal" autocomplete="off" />
        <p v-if="touched && issue" class="text-sm text-destructive">
          {{ $t(`futuresPositions.margin.issues.${issue}`, { scale: settleScale }) }}
        </p>
      </div>
      <SharedFormError :message="futuresError(actions.failure.value)" />
      <DialogFooter class="gap-2">
        <Button variant="outline" class="rounded-full" @click="open = false">{{
          $t('futuresPositions.cancel')
        }}</Button>
        <Button class="rounded-full" :disabled="actions.submitting.value" @click="confirm">
          {{
            actions.submitting.value
              ? $t('futuresPositions.sending')
              : $t(`futuresPositions.margin.confirm.${type}`)
          }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
