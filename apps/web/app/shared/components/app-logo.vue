<script setup lang="ts">
import { ROUTES } from '~/core/navigation/routes';
import { NuxtLink } from '#components';
import SharedBrandMark from '~/shared/components/brand-mark.vue';

/** `label` replaces the brand name (the admin console passes its own name). */
withDefaults(defineProps<{ to?: string; compact?: boolean; label?: string }>(), {
  to: ROUTES.public.home,
  compact: false,
  label: undefined,
});
</script>

<template>
  <NuxtLink :to="to" class="flex items-center gap-2">
    <span
      class="flex size-8 shrink-0 items-center justify-center rounded-md bg-brand p-1.5 text-primary-foreground"
    >
      <SharedBrandMark class="size-full" />
    </span>
    <span :class="compact ? 'sr-only' : 'text-lg font-extrabold tracking-tight text-foreground'">
      {{ label ?? $t('brand.name') }}
    </span>
  </NuxtLink>
</template>
