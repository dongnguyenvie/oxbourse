<script setup lang="ts">
/**
 * Sign-in card shell (web-shell *Sign-in card*): a flat card with the title on the left, 32px
 * padding from `sm` up; on a phone it drops its frame and fills the width.
 */
withDefaults(defineProps<{ title: string; subtitle?: string }>(), {
  subtitle: undefined,
});
</script>

<template>
  <section
    class="w-full max-w-[26.25rem] text-card-foreground sm:rounded-lg sm:border sm:border-border sm:bg-card sm:p-8 sm:shadow-md"
  >
    <h1 class="text-26 leading-tight font-bold">{{ title }}</h1>
    <div v-if="subtitle || $slots.subtitle" class="mt-1.5 text-15 text-muted-foreground">
      <slot name="subtitle">{{ subtitle }}</slot>
    </div>
    <div class="mt-6">
      <slot />
    </div>
    <div v-if="$slots.footer" class="mt-6 flex flex-col items-start gap-2 border-t border-border pt-4">
      <slot name="footer" />
    </div>
  </section>
</template>
