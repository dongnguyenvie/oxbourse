<script setup lang="ts">
// The web version of the member app. Phone-sized screens get the mobile app's
// bottom tab bar; from `md` up the tabs move to a left rail and the content
// stays in a phone-width column. Pages with `wide: true` in their meta
// (settings) get room for two columns; pages with `fill: true` (chat) take the whole area.
import { ChatListener } from '~/features/chat';
import { useHead, useRoute } from '#imports';
import { SafetyHost, SafetyModerationNotice } from '~/features/safety';
import SharedAppAlerts from '~/shared/components/app-alerts.vue';
import LayoutAppRail from '~/shell/app-rail.vue';
import LayoutAppTabBar from '~/shell/app-tab-bar.vue';

useHead({ htmlAttrs: { class: 'theme-app' } });
const route = useRoute();
</script>

<template>
  <div class="theme-app flex min-h-[100dvh] bg-background">
    <LayoutAppRail class="hidden md:flex" />
    <div class="flex min-w-0 flex-1 flex-col">
      <!-- Clears the fixed tab bar: h-16 plus the home-indicator inset. -->
      <main
        class="mx-auto w-full flex-1 pb-[calc(4rem+env(safe-area-inset-bottom))] md:pb-0"
        :class="route.meta.fill ? 'max-w-none' : route.meta.wide ? 'max-w-6xl' : 'max-w-2xl'"
      >
        <slot />
      </main>
    </div>
    <LayoutAppTabBar class="md:hidden" />
  </div>
  <SharedAppAlerts />
  <ChatListener />
  <SafetyHost />
  <SafetyModerationNotice />
</template>
