<script setup lang="ts">
// The web version of the member app. Phone-sized screens get the mobile app's
// bottom tab bar; from `md` up the tabs move to a left rail. Every page sits in
// the same container (WSH-34), so the content width never changes between pages.
import { useHead } from '#imports';
import { FaucetBanner } from '~/features/faucet';
import SharedAppAlerts from '~/shared/components/app-alerts.vue';
import LayoutAppRail from '~/shell/app-rail.vue';
import LayoutAppTabBar from '~/shell/app-tab-bar.vue';

useHead({ htmlAttrs: { class: 'theme-app' } });
</script>

<template>
  <div class="theme-app flex min-h-[100dvh] bg-background">
    <LayoutAppRail class="hidden md:flex" />
    <div class="flex min-w-0 flex-1 flex-col">
      <FaucetBanner />
      <!-- The bottom padding clears the fixed tab bar (h-16) and the home-indicator inset on phones. -->
      <main
        class="page-container flex-1 pt-6 pb-[calc(5.5rem+env(safe-area-inset-bottom))] md:pb-8"
        data-testid="page-container"
      >
        <slot />
      </main>
    </div>
    <LayoutAppTabBar class="md:hidden" />
  </div>
  <SharedAppAlerts />
</template>
