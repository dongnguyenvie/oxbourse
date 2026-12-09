<script setup lang="ts">
import { watch } from 'vue';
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
import { usePositionActions } from '../composables/use-position-actions';

/**
 * XUI-14: "Close at market" asks first: it sends a reduce-only `MARKET` order for the whole
 * position (FUT-4, FUT-12) and shows the mark price it will be measured against.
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

async function confirm() {
  if (!props.position) return;
  const order = await actions.closeAtMarket(props.position);
  if (!order) return;
  pushAlert(t('futuresPositions.close.sent'), { status: 'success' });
  open.value = false;
  emit('done');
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
        <dd class="text-right font-mono tabular-nums">{{ position.quantity }}</dd>
        <dt class="text-muted-foreground">{{ $t('futuresPositions.col.mark') }}</dt>
        <dd class="text-right font-mono tabular-nums">{{ position.markPrice ?? '—' }}</dd>
        <dt class="text-muted-foreground">{{ $t('futuresPositions.col.pnl') }}</dt>
        <dd class="text-right font-mono tabular-nums">{{ position.unrealizedPnl ?? '—' }}</dd>
      </dl>
      <SharedFormError :message="futuresError(actions.failure.value)" />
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
            actions.submitting.value ? $t('futuresPositions.sending') : $t('futuresPositions.close.confirm')
          }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
