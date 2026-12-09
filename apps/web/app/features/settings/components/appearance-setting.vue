<script setup lang="ts">
import { useColorMode } from '#imports';

/**
 * APP-3a: light, dark or the system theme. Kept on the device only
 * (`nuxt-color-mode` in localStorage); the desktop rail and the public header
 * toggle the same preference.
 */
const colorMode = useColorMode();
const OPTIONS = ['light', 'dark', 'system'] as const;
</script>

<template>
  <div class="flex flex-wrap gap-2" role="radiogroup" :aria-label="$t('settings.appearance.title')">
    <button
      v-for="option in OPTIONS"
      :key="option"
      type="button"
      role="radio"
      class="rounded-full border px-4 py-1.5 text-sm transition-colors"
      :class="
        colorMode.preference === option
          ? 'border-primary bg-primary text-primary-foreground'
          : 'border-border hover:border-primary'
      "
      :aria-checked="colorMode.preference === option"
      @click="colorMode.preference = option"
    >
      {{ $t(`settings.appearance.${option}`) }}
    </button>
  </div>
</template>
