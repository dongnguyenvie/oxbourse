<script setup lang="ts">
import { ShieldCheck } from 'lucide-vue-next';
import SharedBrandMark from '~/shared/components/brand-mark.vue';

/**
 * Sign-in card shell (mockup section 03): 52px gradient tile, display title,
 * 32–36px padding. `mark="plum"` swaps the flame for a shield (code entry,
 * consent).
 */
withDefaults(defineProps<{ title: string; subtitle?: string; mark?: 'brand' | 'plum' }>(), {
  subtitle: undefined,
  mark: 'brand',
});
</script>

<template>
  <section
    class="w-full max-w-[26.25rem] rounded-2xl border border-border bg-card px-6 pt-9 pb-7 text-card-foreground shadow-md sm:px-8"
  >
    <span
      class="mx-auto mb-4.5 flex size-13 items-center justify-center rounded-lg p-3 text-white"
      :class="mark === 'plum' ? 'bg-plum shadow-plum' : 'bg-brand shadow-brand'"
      aria-hidden="true"
    >
      <ShieldCheck v-if="mark === 'plum'" class="size-6.5" />
      <SharedBrandMark v-else class="size-full" />
    </span>
    <h1 class="text-center font-display text-26 leading-tight font-bold">{{ title }}</h1>
    <div v-if="subtitle || $slots.subtitle" class="mt-2 text-center text-15 text-soft-foreground">
      <slot name="subtitle">{{ subtitle }}</slot>
    </div>
    <div class="mt-6">
      <slot />
    </div>
    <div v-if="$slots.footer" class="mt-5 flex flex-col items-center gap-2 text-center">
      <slot name="footer" />
    </div>
  </section>
</template>
