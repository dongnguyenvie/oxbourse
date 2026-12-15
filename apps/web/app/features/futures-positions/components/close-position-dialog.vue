<script setup lang="ts">
import { computed, watch } from 'vue';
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
import { rejectReasonKey } from '~/features/futures-trade';
import { usePositionActions } from '../composables/use-position-actions';

/**
 * XUI-14, XUI-34: "Close at market" asks first: it sends a reduce-only `MARKET` order for the whole
 * position (FUT-4, FUT-12) and shows the mark price it will be measured against. The answer's
 * status decides what the member is told: a rejection shows its reason, a waiting or partly filled
 * order is not "closed", and the position and balances reload after every attempt. A close with no
 * final answer is resent as it was, so a repeat never closes twice.
 */
const props = defineProps<{ position: FuturesPosition | null }>();
const open = defineModel<boolean>('open', { required: true });
const emit = defineEmits<{ done: [] }>();

const { t } = useI18n();
const futuresError = useErrorMessage('futuresPositions');
const actions = usePositionActions();

watch(open, (isOpen) => {
  if (isOpen) actions.reset();
});

const pendingClose = computed(() => !!props.position && actions.hasOpenClose(props.position));

/** The text of the last answer, shown in the dialog while it stays open. */
const answer = computed(() => {
  const kind = actions.outcome.value?.kind;
  if (!kind) return null;
  const reason = t(`futuresTrade.form.rejectReasons.${rejectReasonKey(actions.order.value?.rejectReason)}`);
  return { kind, text: t(`futuresPositions.close.outcome.${kind}`, { reason }) };
});

async function confirm() {
  if (!props.position) return;
  const result = await actions.closeAtMarket(props.position);
  // the position, the orders and the balances are reloaded whatever the answer was
  emit('done');
  if (!result) return;
  if (result.kind === 'FILLED' || result.kind === 'WAITING') {
    pushAlert(t(`futuresPositions.close.outcome.${result.kind}`), {
      status: result.kind === 'FILLED' ? 'success' : 'info',
    });
    open.value = false;
  }
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent v-if="position" class="max-w-md rounded-xl">
      <DialogHeader>
        <DialogTitle>{{ $t('futuresPositions.close.title', { symbol: position.symbol }) }}</DialogTitle>
        <DialogDescription>{{ $t('futuresPositions.close.body') }}</DialogDescription>
      </DialogHeader>
      <dl class="grid grid-cols-2 gap-x-4 gap-y-1 text-sm">
        <dt class="text-muted-foreground">{{ $t('futuresPositions.col.side') }}</dt>
        <dd class="text-right">{{ $t(`futuresPositions.direction.${position.direction}`) }}</dd>
        <dt class="text-muted-foreground">{{ $t('futuresPositions.col.size') }}</dt>
        <dd class="text-right num">{{ position.quantity }}</dd>
        <dt class="text-muted-foreground">{{ $t('futuresPositions.col.mark') }}</dt>
        <dd class="text-right num">{{ position.markPrice ?? '—' }}</dd>
        <dt class="text-muted-foreground">{{ $t('futuresPositions.col.pnl') }}</dt>
        <dd class="text-right num">{{ position.unrealizedPnl ?? '—' }}</dd>
      </dl>
      <p v-if="pendingClose && !answer && !actions.failure.value" class="text-sm text-warning" role="status">
        {{ $t('futuresPositions.close.inProgress') }}
      </p>
      <p
        v-if="answer"
        class="text-sm"
        :class="answer.kind === 'PARTIAL' ? 'text-warning' : 'text-destructive'"
        role="alert"
      >
        {{ answer.text }}
      </p>
      <SharedFormError :message="futuresError(actions.failure.value)" />
      <p v-if="pendingClose && actions.failure.value" class="text-sm text-warning" role="status">
        {{ $t('futuresPositions.close.unknown') }}
      </p>
      <p class="text-xs text-muted-foreground">{{ $t('futuresPositions.close.estimate') }}</p>
      <DialogFooter class="gap-2">
        <Button variant="outline" class="rounded-full" @click="open = false">{{
          $t('futuresPositions.cancel')
        }}</Button>
        <Button
          variant="destructive"
          class="rounded-full"
          :disabled="actions.submitting.value"
          @click="confirm"
        >
          {{
            actions.submitting.value
              ? $t('futuresPositions.sending')
              : pendingClose
                ? $t('futuresPositions.close.checkAgain')
                : answer
                  ? $t('futuresPositions.close.again')
                  : $t('futuresPositions.close.confirm')
          }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
