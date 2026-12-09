<script setup lang="ts">
import { computed } from 'vue';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '~/shared/ui/dialog';

/** A chat photo full size; Escape or a click outside closes it. */
const url = defineModel<string | null>('url', { required: true });
const open = computed({
  get: () => !!url.value,
  set: (value) => {
    if (!value) url.value = null;
  },
});
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-[min(90vw,64rem)] border-0 bg-transparent p-0 shadow-none">
      <DialogTitle class="sr-only">{{ $t('chat.photo') }}</DialogTitle>
      <DialogDescription class="sr-only">{{ $t('chat.photoDescription') }}</DialogDescription>
      <img v-if="url" :src="url" alt="" class="mx-auto max-h-[85vh] w-auto rounded-lg object-contain" />
    </DialogContent>
  </Dialog>
</template>
