<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from '~/shared/utils/cn';

const props = defineProps<{
  class?: HTMLAttributes['class'];
}>();
</script>

<template>
  <div
    data-slot="card"
    :class="
      cn('bg-card text-card-foreground flex flex-col gap-4 rounded-lg border py-5 shadow-xs', props.class)
    "
  >
    <slot />
  </div>
</template>
