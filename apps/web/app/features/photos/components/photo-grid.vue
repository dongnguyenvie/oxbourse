<script setup lang="ts">
import { PHOTO_LIMITS } from '@repo/core';
import { ImagePlus, X } from 'lucide-vue-next';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import type { useMyPhotos } from '../composables/use-my-photos';
import { computed, ref } from 'vue';
import SharedFormError from '~/shared/components/form-error.vue';
import SharedSpinner from '~/shared/components/spinner.vue';

/**
 * The 3 × 3 photo grid: photos in position order (the first is the main
 * photo), uploads in flight, then empty slots. Files arrive by the
 * file picker or by dropping them anywhere on the grid; photos are reordered
 * by dragging one tile onto another, or with Alt + arrow keys.
 */
const props = defineProps<{ state: ReturnType<typeof useMyPhotos> }>();

const photoError = useErrorMessage('photos');
const fileInput = ref<HTMLInputElement | null>(null);
const dropActive = ref(false);
const dragFrom = ref<number | null>(null);

const photos = computed(() => props.state.photos.value);
const uploads = computed(() => props.state.uploads.value);
const emptySlots = computed(() => Math.max(0, PHOTO_LIMITS.max - photos.value.length - uploads.value.length));
const errorMessage = computed(() => photoError(props.state.failure.value));

function pickFiles() {
  fileInput.value?.click();
}

function onPicked(event: Event) {
  const input = event.target as HTMLInputElement;
  if (input.files?.length) props.state.addFiles(input.files);
  input.value = '';
}

function hasFiles(event: DragEvent) {
  return event.dataTransfer?.types.includes('Files') ?? false;
}

function onDragOver(event: DragEvent) {
  if (!hasFiles(event)) return;
  event.preventDefault();
  dropActive.value = true;
}

function onDrop(event: DragEvent) {
  dropActive.value = false;
  if (!hasFiles(event)) return;
  event.preventDefault();
  if (event.dataTransfer?.files.length) props.state.addFiles(event.dataTransfer.files);
}

function onTileDragStart(index: number, event: DragEvent) {
  dragFrom.value = index;
  event.dataTransfer?.setData('text/plain', String(index));
  if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move';
}

function onTileDrop(index: number, event: DragEvent) {
  if (hasFiles(event) || dragFrom.value === null) return;
  event.preventDefault();
  event.stopPropagation();
  const from = dragFrom.value;
  dragFrom.value = null;
  void props.state.movePhoto(from, index);
}

function onTileKey(index: number, event: KeyboardEvent) {
  if (!event.altKey) return;
  const step =
    event.key === 'ArrowLeft' || event.key === 'ArrowUp'
      ? -1
      : event.key === 'ArrowRight' || event.key === 'ArrowDown'
        ? 1
        : 0;
  if (!step) return;
  event.preventDefault();
  void props.state.movePhoto(index, index + step);
}
</script>

<template>
  <div class="flex flex-col gap-3">
    <div
      class="grid grid-cols-3 gap-2 rounded-2xl p-1 transition-colors"
      :class="dropActive ? 'bg-primary/10 ring-2 ring-primary ring-dashed' : ''"
      :aria-label="$t('photos.gridLabel')"
      role="list"
      @dragover="onDragOver"
      @dragleave="dropActive = false"
      @drop="onDrop"
    >
      <div
        v-for="(photo, index) in photos"
        :key="photo.id"
        role="listitem"
        tabindex="0"
        draggable="true"
        class="group relative aspect-[3/4] cursor-grab overflow-hidden rounded-xl bg-muted outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
        :class="{ 'opacity-50': dragFrom === index }"
        :aria-label="$t('photos.photoLabel', { position: index + 1 })"
        @dragstart="onTileDragStart(index, $event)"
        @dragend="dragFrom = null"
        @dragover.prevent
        @drop="onTileDrop(index, $event)"
        @keydown="onTileKey(index, $event)"
      >
        <img :src="photo.url" alt="" class="size-full object-cover" draggable="false" />
        <span
          v-if="index === 0"
          class="absolute left-1.5 top-1.5 rounded-full bg-primary px-2 py-0.5 text-3xs font-semibold text-primary-foreground"
        >
          {{ $t('photos.main') }}
        </span>
        <button
          type="button"
          class="absolute right-1.5 top-1.5 flex size-7 items-center justify-center rounded-full bg-background/90 text-foreground shadow"
          :aria-label="$t('photos.delete')"
          @click="state.deletePhoto(photo.id)"
        >
          <X class="size-4" />
        </button>
      </div>

      <div
        v-for="upload in uploads"
        :key="upload.key"
        role="listitem"
        class="relative aspect-[3/4] overflow-hidden rounded-xl bg-muted"
      >
        <img :src="upload.previewUrl" alt="" class="size-full object-cover opacity-60" />
        <div v-if="!upload.failure" class="absolute inset-0 flex flex-col items-center justify-center gap-1">
          <SharedSpinner size="lg" class="text-primary" />
          <span class="text-xs font-semibold">{{ Math.round(upload.progress * 100) }}%</span>
          <div class="absolute inset-x-2 bottom-2 h-1 overflow-hidden rounded-full bg-background/70">
            <div
              class="h-full bg-primary transition-[width]"
              :style="{ width: `${upload.progress * 100}%` }"
            />
          </div>
        </div>
        <div
          v-else
          class="absolute inset-0 flex flex-col items-center justify-center gap-1 bg-destructive/70 p-2 text-center"
        >
          <span class="text-xs font-semibold text-white">{{ photoError(upload.failure) }}</span>
          <button type="button" class="text-xs text-white underline" @click="state.dismissUpload(upload.key)">
            {{ $t('common.dismiss') }}
          </button>
        </div>
      </div>

      <button
        v-for="slot in emptySlots"
        :key="`empty-${slot}`"
        type="button"
        role="listitem"
        class="flex aspect-[3/4] items-center justify-center rounded-xl border-2 border-dashed border-input text-muted-foreground transition-colors hover:border-primary hover:text-primary"
        :aria-label="$t('photos.add')"
        @click="pickFiles"
      >
        <ImagePlus class="size-6" />
      </button>
    </div>

    <input
      ref="fileInput"
      type="file"
      accept="image/jpeg,image/png,image/webp,image/heic,.heic"
      multiple
      class="sr-only"
      tabindex="-1"
      aria-hidden="true"
      @change="onPicked"
    />

    <p class="text-xs text-muted-foreground">{{ $t('photos.hint') }}</p>
    <SharedFormError :message="errorMessage" />
  </div>
</template>
