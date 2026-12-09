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

/** A yes / no step before an admin change that is hard to undo. */
defineProps<{ title: string; body: string; confirmLabel: string; destructive?: boolean; busy?: boolean }>();
const emit = defineEmits<{ confirm: [] }>();
const open = defineModel<boolean>('open', { required: true });
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md">
      <DialogHeader>
        <DialogTitle>{{ title }}</DialogTitle>
        <DialogDescription>{{ body }}</DialogDescription>
      </DialogHeader>
      <DialogFooter class="gap-2">
        <Button variant="outline" :disabled="busy" @click="open = false">{{
          $t('admin.actions.cancel')
        }}</Button>
        <Button
          :variant="destructive ? 'destructive' : 'default'"
          :disabled="busy"
          @click="emit('confirm')"
          >{{ confirmLabel }}</Button
        >
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
