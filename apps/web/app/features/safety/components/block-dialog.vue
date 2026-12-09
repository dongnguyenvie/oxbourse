<script setup lang="ts">
import { ErrorCode } from '@repo/core';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import type { SafetyTarget } from '../safety-types';
import { useBlockUser } from '../composables/use-block-user';
import { computed } from 'vue';
import { useI18n } from '#imports';
import { pushAlert } from '~/core/shell/alerts-store';
import { Button } from '~/shared/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '~/shared/ui/dialog';

/**
 * SAF-1..7: confirm, then `blockUser`. Silent for the other member and
 * permanent (no unblock, SAF-6). `NOT_FOUND` counts as done: the account is
 * gone either way.
 */
const props = defineProps<{ target: SafetyTarget }>();
const open = defineModel<boolean>('open', { required: true });
const emit = defineEmits<{ blocked: [] }>();

const { t } = useI18n();
const errorMessage = useErrorMessage('safety');
const block = useBlockUser();
const name = computed(() => props.target.name ?? t('safety.someone'));

async function confirm() {
  const failure = await block.block(props.target.userId);
  if (failure && failure.code !== ErrorCode.NOT_FOUND) {
    pushAlert(errorMessage(failure), { status: 'error' });
    return;
  }
  open.value = false;
  pushAlert(t('safety.block.done', { name: name.value }), { status: 'success' });
  emit('blocked');
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-sm rounded-xl">
      <DialogHeader>
        <DialogTitle>{{ $t('safety.block.title', { name }) }}</DialogTitle>
        <DialogDescription>{{ $t('safety.block.body', { name }) }}</DialogDescription>
      </DialogHeader>
      <DialogFooter class="gap-2">
        <Button variant="outline" class="rounded-full" :disabled="block.pending.value" @click="open = false">
          {{ $t('safety.cancel') }}
        </Button>
        <Button variant="destructive" class="rounded-full" :disabled="block.pending.value" @click="confirm">
          {{ $t('safety.block.confirm') }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
