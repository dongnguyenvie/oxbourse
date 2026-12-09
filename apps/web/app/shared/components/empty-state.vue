<script setup lang="ts">
import type { Component } from 'vue';
import { Sparkles } from 'lucide-vue-next';

/** Centered icon + title + description — what a screen shows before it has content. */
withDefaults(defineProps<{ title: string; description?: string; icon?: Component }>(), {
  description: undefined,
  icon: () => Sparkles,
});
</script>

<template>
  <div class="flex flex-col items-center px-6 py-16 text-center">
    <span class="flex size-16 items-center justify-center rounded-full bg-primary/10 text-primary">
      <component :is="icon" class="size-7" />
    </span>
    <p class="mt-4 text-base font-semibold text-foreground">{{ title }}</p>
    <p v-if="description" class="mt-1 max-w-sm text-sm text-muted-foreground">{{ description }}</p>
    <div v-if="$slots.default" class="mt-5">
      <slot />
    </div>
  </div>
</template>
