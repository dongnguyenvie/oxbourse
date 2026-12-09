<script setup lang="ts">
import type { Locale } from '@repo/core';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '~/shared/ui/dialog';

/** Preview (MKT-7): the rendered email for one locale, in a sandboxed frame. */
defineProps<{ html: string | null; subject: string; locale: Locale }>();
const open = defineModel<boolean>('open', { required: true });
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-3xl">
      <DialogHeader>
        <DialogTitle>{{ subject }}</DialogTitle>
        <DialogDescription>{{ $t(`admin.campaigns.locales.${locale}`) }}</DialogDescription>
      </DialogHeader>
      <iframe
        v-if="html !== null"
        :srcdoc="html"
        sandbox=""
        class="h-[70vh] w-full rounded-md border bg-white"
        :title="$t('admin.campaigns.preview')"
      />
    </DialogContent>
  </Dialog>
</template>
