<script setup lang="ts">
import { MESSAGE_LIMITS } from '@repo/core';
import { ImagePlus, SendHorizontal } from 'lucide-vue-next';
import { computed, ref } from 'vue';
import { Button } from '~/shared/ui/button';

/**
 * The message box (WEB-62): `Enter` sends, `Shift+Enter` breaks the line
 * (not while an IME is composing). A pasted image or the photo button sends a
 * photo. Typing is reported to the conversation, which throttles it (CHA-19).
 */
const props = defineProps<{ disabled?: boolean }>();
const emit = defineEmits<{
  send: [text: string];
  photos: [files: File[]];
  typing: [];
  idle: [];
}>();
const text = defineModel<string>({ required: true });

const fileInput = ref<HTMLInputElement | null>(null);
const box = ref<HTMLTextAreaElement | null>(null);

const length = computed(() => text.value.trim().length);
const tooLong = computed(() => length.value > MESSAGE_LIMITS.textMax);
const canSend = computed(() => !props.disabled && length.value > 0 && !tooLong.value);

function submit() {
  if (canSend.value) emit('send', text.value);
}

function onKeydown(event: KeyboardEvent) {
  if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
  event.preventDefault();
  submit();
}

function onInput() {
  if (text.value.trim()) emit('typing');
  else emit('idle');
}

function onPaste(event: ClipboardEvent) {
  const files = [...(event.clipboardData?.files ?? [])].filter((file) => file.type.startsWith('image/'));
  if (!files.length) return;
  event.preventDefault();
  emit('photos', files);
}

function onFiles(event: Event) {
  const input = event.target as HTMLInputElement;
  const files = [...(input.files ?? [])];
  input.value = '';
  if (files.length) emit('photos', files);
}

defineExpose({ focus: () => box.value?.focus() });
</script>

<template>
  <form class="flex items-end gap-2 border-t border-border bg-card px-3 py-2.5" @submit.prevent="submit">
    <Button
      type="button"
      variant="ghost"
      size="icon"
      class="size-10.5 shrink-0 text-soft-foreground"
      :disabled="disabled"
      :aria-label="$t('chat.composer.photo')"
      @click="fileInput?.click()"
    >
      <ImagePlus class="size-5" />
    </Button>
    <input ref="fileInput" type="file" accept="image/*" multiple class="hidden" @change="onFiles" />
    <div class="flex min-w-0 flex-1 flex-col">
      <textarea
        ref="box"
        v-model="text"
        rows="1"
        class="field-sizing-content max-h-40 min-h-10.5 w-full resize-none rounded-[1.3125rem] border border-border bg-secondary px-4 py-2.5 text-15 leading-snug outline-none transition-[border-color,box-shadow] placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-4 focus-visible:ring-ring/20"
        :placeholder="$t('chat.composer.placeholder')"
        :aria-label="$t('chat.composer.placeholder')"
        :aria-invalid="tooLong || undefined"
        :disabled="disabled"
        enterkeyhint="send"
        @keydown="onKeydown"
        @input="onInput"
        @blur="emit('idle')"
        @paste="onPaste"
      />
      <span
        v-if="length > MESSAGE_LIMITS.textMax - 100"
        class="px-4 pt-1 text-right text-xs"
        :class="tooLong ? 'text-destructive' : 'text-muted-foreground'"
      >
        {{ $t('chat.composer.counter', { count: length, max: MESSAGE_LIMITS.textMax }) }}
      </span>
    </div>
    <Button
      type="submit"
      variant="primary"
      size="icon"
      class="size-10.5 shrink-0"
      :disabled="!canSend"
      :aria-label="$t('chat.composer.send')"
    >
      <SendHorizontal class="size-5" />
    </Button>
  </form>
</template>
