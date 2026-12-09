<script setup lang="ts">
import { Button } from '~/shared/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '~/shared/ui/dialog';

/** Cancel a scheduled campaign: it goes back to draft (MKT-11). */
defineProps<{ busy: boolean }>();
const open = defineModel<boolean>('open', { required: true });
const emit = defineEmits<{ confirm: [] }>();
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md">
      <DialogHeader>
        <DialogTitle>{{ $t('admin.campaigns.cancelTitle') }}</DialogTitle>
        <DialogDescription>{{ $t('admin.campaigns.cancelIntro') }}</DialogDescription>
      </DialogHeader>
      <DialogFooter>
        <Button variant="outline" :disabled="busy" @click="open = false">{{
          $t('admin.actions.back')
        }}</Button>
        <Button variant="destructive" :disabled="busy" @click="emit('confirm')">{{
          $t('admin.campaigns.cancel')
        }}</Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
