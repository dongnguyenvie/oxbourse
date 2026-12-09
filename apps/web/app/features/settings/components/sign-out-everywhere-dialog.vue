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

/**
 * ACC-130: "Sign out everywhere" ends every session, this one included,
 * so it asks first; it sits right under "Sign out" and is easy to hit.
 */
defineProps<{ pending: boolean }>();
const open = defineModel<boolean>('open', { required: true });
const emit = defineEmits<{ confirm: [] }>();
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md rounded-xl">
      <DialogHeader>
        <DialogTitle>{{ $t('settings.signOutEverywhereConfirm.title') }}</DialogTitle>
        <DialogDescription>{{ $t('settings.signOutEverywhereConfirm.body') }}</DialogDescription>
      </DialogHeader>
      <DialogFooter class="gap-2">
        <Button variant="outline" class="rounded-full" @click="open = false">{{
          $t('settings.signOutEverywhereConfirm.cancel')
        }}</Button>
        <Button variant="destructive" class="rounded-full" :disabled="pending" @click="emit('confirm')">
          {{ $t('settings.signOutEverywhereConfirm.confirm') }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
