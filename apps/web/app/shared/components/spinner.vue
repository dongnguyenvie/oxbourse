<script setup lang="ts">
import { Loader2 } from 'lucide-vue-next';
import { computed } from 'vue';
import { Skeleton } from '~/shared/ui/skeleton';

// ENG-146: the one loading spinner. Inside a button or next to a progress
// label it is decoration (the text says what is happening); `pane` is an area
// whose content is still loading: skeleton rows as wide as the area, announced
// as "Loading" (WSH-35). A card with a known shape draws its own `Skeleton`.
const props = withDefaults(defineProps<{ size?: 'sm' | 'md' | 'lg'; pane?: boolean }>(), {
  size: undefined,
  pane: false,
});

const SIZES = { sm: 'size-4', md: 'size-5', lg: 'size-6' } as const;
const sizeClass = computed(() => SIZES[props.size ?? 'sm']);
</script>

<template>
  <div v-if="pane" class="flex w-full flex-col gap-2 p-4" role="status" :aria-label="$t('common.loading')">
    <Skeleton v-for="n in 6" :key="n" class="h-10 w-full" />
  </div>
  <Loader2 v-else class="animate-spin motion-reduce:animate-none" :class="sizeClass" aria-hidden="true" />
</template>
