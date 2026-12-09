<script setup lang="ts">
import { useHead } from '#imports';
import SharedAppAlerts from '~/shared/components/app-alerts.vue';
import LayoutPublicFooter from '~/shell/public-footer.vue';
import LayoutPublicHeader from '~/shell/public-header.vue';

// Public pages: landing, legal, support. Scope class on <html> too, so
// teleported UI (dialogs, dropdowns) rendered outside this tree resolves the
// same tokens.
useHead({ htmlAttrs: { class: 'theme-app' } });
</script>

<template>
  <div class="theme-app flex min-h-[100dvh] flex-col bg-background">
    <LayoutPublicHeader />
    <main class="flex-1">
      <slot />
    </main>
    <LayoutPublicFooter />
  </div>
  <SharedAppAlerts />
</template>
