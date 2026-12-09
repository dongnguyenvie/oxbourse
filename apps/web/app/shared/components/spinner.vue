<script setup lang="ts">
import { Loader2 } from 'lucide-vue-next';
import { computed } from 'vue';

// ENG-146: the one loading spinner. Inside a button or next to a progress
// label it is decoration (the text says what is happening); `pane` centres it
// in an area whose content is still loading and announces "Loading". A list or
// card with a known shape shows a `Skeleton` instead.
const props = withDefaults(defineProps<{ size?: 'sm' | 'md' | 'lg'; pane?: boolean }>(), {
  size: undefined,
  pane: false,
});

const SIZES = { sm: 'size-4', md: 'size-5', lg: 'size-6' } as const;
const sizeClass = computed(() => SIZES[props.size ?? (props.pane ? 'lg' : 'sm')]);
</script>

<template>
  <div v-if="pane" class="flex justify-center py-16" role="status" :aria-label="$t('common.loading')">
    <Loader2
      class="animate-spin text-muted-foreground motion-reduce:animate-none"
      :class="sizeClass"
      aria-hidden="true"
    />
  </div>
  <Loader2 v-else class="animate-spin motion-reduce:animate-none" :class="sizeClass" aria-hidden="true" />
</template>
