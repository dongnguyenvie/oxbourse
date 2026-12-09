<script setup lang="ts">
import { UserFlagType } from '@repo/core';
import type { FlagQueueRow } from '~/features/admin-queues';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Button } from '~/shared/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '~/shared/ui/dialog';

defineProps<{ flag: FlagQueueRow | null; saving: boolean }>();
const open = defineModel<boolean>('open', { required: true });
const emit = defineEmits<{ confirm: [] }>();
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md">
      <DialogHeader>
        <DialogTitle>{{ $t('admin.queues.flags.dismissTitle') }}</DialogTitle>
        <DialogDescription>
          {{
            flag?.type === UserFlagType.AUTO_HIDDEN
              ? $t('admin.queues.flags.dismissAutoHidden')
              : $t('admin.queues.flags.dismissIntro')
          }}
        </DialogDescription>
      </DialogHeader>
      <DialogFooter>
        <Button variant="outline" :disabled="saving" @click="open = false">{{
          $t('admin.actions.cancel')
        }}</Button>
        <Button :disabled="saving" @click="emit('confirm')">
          <SharedSpinner v-if="saving" />
          {{ $t('admin.queues.flags.dismiss') }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
