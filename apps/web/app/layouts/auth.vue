<script setup lang="ts">
import { useHead } from '#imports';
import SharedAppAlerts from '~/shared/components/app-alerts.vue';
import SharedAppLogo from '~/shared/components/app-logo.vue';
import SharedColorModeToggle from '~/shared/components/color-mode-toggle.vue';
import SharedLanguageSwitcher from '~/shared/components/language-switcher.vue';

useHead({ htmlAttrs: { class: 'theme-app' } });
</script>

<template>
  <div class="theme-app flex min-h-[100dvh] flex-col bg-background">
    <header class="flex h-16 items-center justify-between px-4 sm:px-6">
      <SharedAppLogo />
      <div class="flex items-center gap-2">
        <SharedLanguageSwitcher />
        <SharedColorModeToggle class="size-9" />
      </div>
    </header>
    <main class="flex flex-1 items-start justify-center px-4 pb-16 pt-6 sm:items-center sm:pt-0">
      <slot />
    </main>
  </div>
  <SharedAppAlerts />
</template>
